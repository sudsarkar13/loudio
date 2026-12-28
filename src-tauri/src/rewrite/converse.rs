//! A conversation with the local model: its answer as it is written, and the
//! tools it asks for. The same server does the rewriting, so both go on while
//! one model is in memory.

use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use tauri::AppHandle;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    sync::watch,
};

use super::{ensure_started, ensure_started_with, model_ready, server_error, stop, wanted, BASE_CONTEXT, SERVER};

/// Between two pieces of an answer. The first takes longest: the model reads
/// the whole conversation before it.
const SILENCE: Duration = Duration::from_secs(240);
/// How long the larger room is kept after the last answer.
const KEEP_ROOM: Duration = Duration::from_secs(300);
/// Crashed, or ended by the system for want of memory.
const ENDED: &str = "The program that runs the model ended before the answer was finished. Try again, and Loudio starts it anew.";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// JSON, as the model wrote it: not always valid.
    pub arguments: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    pub text: String,
    pub calls: Vec<ToolCall>,
    /// Tokens of the conversation and the answer together; 0 if not told.
    pub used: u32,
    /// The person stopped it: what there is of it is in `text`.
    pub stopped: bool,
    /// It ran out of room before it was finished.
    pub cut: bool,
    /// What a model that can think thought before it answered, and for how long.
    pub thought: String,
    pub thought_ms: u64,
}

/// How many tokens a conversation may take. Rewriting has its own beside it.
pub fn room() -> u32 {
    const LARGE_MEMORY: u64 = 15 * 1024 * 1024 * 1024;
    if crate::model_info::memory_bytes().is_some_and(|bytes| bytes >= LARGE_MEMORY) {
        16_384
    } else {
        6_144
    }
}

/// How many tokens the model in use may think for before it answers: 0 when
/// it cannot, or the person chose Off. Rewriting never thinks.
pub fn thinking_budget(app: &AppHandle) -> u32 {
    if !super::chosen_model(app).thinks {
        return 0;
    }
    let level = crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .map(|settings| settings.chat_thinking)
        .unwrap_or_default();
    match level.as_str() {
        "low" => 256,
        "medium" => 1024,
        "high" => 4096,
        _ => 0,
    }
}

pub async fn converse(
    app: &AppHandle,
    messages: &[Value],
    tools: &[Value],
    max_tokens: u32,
    thinking: u32,
    stopping: &mut watch::Receiver<bool>,
    mut on_text: impl FnMut(&str, bool),
) -> Result<Turn> {
    if !model_ready(app) {
        return Err(anyhow!("No model is downloaded yet. Get one in Settings, under Models."));
    }
    let port = tokio::select! {
        port = ensure_started_with(app, room() + BASE_CONTEXT) => port?,
        _ = stopping.wait_for(|stop| *stop) => return Ok(Turn { stopped: true, ..Turn::default() }),
    };
    let turn = ask(port, &request(messages, tools, max_tokens, thinking).to_string(), stopping, &mut on_text).await;
    if let Ok(mut last) = LAST_ANSWER.lock() {
        *last = Some(Instant::now());
    }
    release_later(app);
    turn
}

/// `thinking` tokens are allowed for thinking, on top of the answer's.
fn request(messages: &[Value], tools: &[Value], max_tokens: u32, thinking: u32) -> Value {
    let mut request = json!({
        "messages": messages,
        "temperature": 0.3,
        "max_tokens": max_tokens + thinking,
        "cache_prompt": true,
        "stream": true,
        "stream_options": { "include_usage": true },
        "chat_template_kwargs": { "enable_thinking": thinking > 0 },
    });
    if thinking > 0 {
        request["thinking_budget_tokens"] = thinking.into();
    }
    if !tools.is_empty() {
        request["tools"] = Value::from(tools.to_vec());
    }
    request
}

/// For measuring a model: the same request and reading as a chat, on a
/// server already running.
#[cfg(test)]
pub async fn converse_on(port: u16, messages: &[Value], tools: &[Value], max_tokens: u32, thinking: u32) -> Result<Turn> {
    let (_keep, mut stopping) = watch::channel(false);
    ask(port, &request(messages, tools, max_tokens, thinking).to_string(), &mut stopping, &mut |_, _| {}).await
}

static LAST_ANSWER: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// Gives the room back once no chat has used it for a while.
fn release_later(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(KEEP_ROOM + Duration::from_secs(1)).await;
        let quiet = LAST_ANSWER.lock().is_ok_and(|last| last.is_some_and(|at| at.elapsed() >= KEEP_ROOM));
        let large = SERVER.lock().await.as_ref().is_some_and(|server| server.context > BASE_CONTEXT);
        if !quiet || !large {
            return;
        }
        stop().await;
        let settings = crate::paths::settings_path(&app).and_then(|path| crate::models::AppSettings::load_or_default(&path));
        if settings.is_ok_and(|settings| wanted(&app, &settings)) {
            let _ = ensure_started(&app).await;
        }
    });
}

async fn ask(
    port: u16,
    body: &str,
    stopping: &mut watch::Receiver<bool>,
    on_text: &mut impl FnMut(&str, bool),
) -> Result<Turn> {
    let _in_use = super::InUse::new();
    let answer = send(port, body, stopping, on_text).await;
    answer.map_err(|error| if error.is::<std::io::Error>() { anyhow!(ENDED) } else { error })
}

async fn send(
    port: u16,
    body: &str,
    stopping: &mut watch::Receiver<bool>,
    on_text: &mut impl FnMut(&str, bool),
) -> Result<Turn> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await?;
    read_answer(BufReader::new(stream), stopping, on_text).await
}

/// Reads an answer until it ends, the person stops it, or nothing comes.
/// Leaving the connection is what stops the model.
async fn read_answer<R: AsyncRead + Unpin>(
    mut reader: BufReader<R>,
    stopping: &mut watch::Receiver<bool>,
    on_text: &mut impl FnMut(&str, bool),
) -> Result<Turn> {
    let mut turn = Turn::default();
    let mut thinking: Option<(Instant, Instant)> = None;
    let reading = async {
        let (status, chunked) = read_head(&mut reader).await?;
        let mut body = Body { reader, chunked, left: 0, ended: false };
        if status != 200 {
            let mut said = String::new();
            while let Some(line) = body.line().await? {
                said.push_str(&line);
            }
            return Err(server_error(status, &said));
        }
        loop {
            let line = tokio::time::timeout(SILENCE, body.line())
                .await
                .map_err(|_| anyhow!("The local model stopped answering"))??;
            let Some(line) = line else { break };
            let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
            if data == "[DONE]" {
                break;
            }
            if take_piece(&mut turn, data, on_text)? {
                let now = Instant::now();
                thinking = Some((thinking.map_or(now, |(began, _)| began), now));
            }
        }
        Ok(())
    };
    let stopped = tokio::select! {
        done = reading => { done?; false }
        _ = stopping.wait_for(|stop| *stop) => true,
    };
    turn.stopped = stopped;
    turn.thought = turn.thought.trim().to_string();
    turn.thought_ms = thinking.map_or(0, |(began, ended)| ended.duration_since(began).as_millis() as u64);
    if stopped {
        // Half a tool call is of no use.
        turn.calls.clear();
    } else if turn.calls.is_empty() {
        if let Some(calls) = calls_in_text(&turn.text) {
            turn.text.clear();
            turn.calls = calls;
        }
        // Gemma's own way to write one, when it has no tools to call.
        if let Some(at) = turn.text.find("<|tool_call") {
            turn.text.truncate(at);
        }
    }
    for (index, call) in turn.calls.iter_mut().enumerate() {
        if call.id.is_empty() {
            call.id = format!("call-{index}");
        }
    }
    turn.text = turn.text.trim().to_string();
    Ok(turn)
}

/// Takes one piece of the answer; true when it was a piece of thinking.
fn take_piece(turn: &mut Turn, data: &str, on_text: &mut impl FnMut(&str, bool)) -> Result<bool> {
    let piece: Value = serde_json::from_str(data)?;
    if piece["error"].is_object() {
        return Err(server_error(500, data));
    }
    if let Some(used) = piece["usage"]["total_tokens"].as_u64() {
        turn.used = used as u32;
    }
    turn.cut |= piece["choices"][0]["finish_reason"] == "length";
    let delta = &piece["choices"][0]["delta"];
    let thought = delta["reasoning_content"].as_str().filter(|text| !text.is_empty());
    if let Some(text) = thought {
        turn.thought.push_str(text);
        on_text(text, true);
    }
    if let Some(text) = delta["content"].as_str().filter(|text| !text.is_empty()) {
        turn.text.push_str(text);
        on_text(text, false);
    }
    for part in delta["tool_calls"].as_array().into_iter().flatten() {
        let index = part["index"].as_u64().unwrap_or(0) as usize;
        if index > 15 {
            continue;
        }
        if turn.calls.len() <= index {
            turn.calls.resize(index + 1, ToolCall::default());
        }
        let call = &mut turn.calls[index];
        if let Some(id) = part["id"].as_str() {
            call.id = id.to_string();
        }
        if let Some(name) = part["function"]["name"].as_str() {
            call.name.push_str(name);
        }
        if let Some(arguments) = part["function"]["arguments"].as_str() {
            call.arguments.push_str(arguments);
        }
    }
    Ok(thought.is_some())
}

/// Small models sometimes write the call out as text instead of making it.
fn calls_in_text(text: &str) -> Option<Vec<ToolCall>> {
    let text = text.trim();
    // Small models often put the call in a code block.
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|inner| inner.trim_end().strip_suffix("```"))
        .map_or(text, str::trim);
    let pieces: Vec<&str> = if text.contains("<tool_call>") {
        text.split("<tool_call>").skip(1).map(|rest| rest.split("</tool_call>").next().unwrap_or(rest)).collect()
    } else if text.starts_with('{') && text.ends_with('}') {
        vec![text]
    } else {
        return None;
    };
    let calls: Vec<ToolCall> = pieces
        .iter()
        .filter_map(|piece| serde_json::from_str::<Value>(piece.trim()).ok())
        .filter_map(|call| {
            let arguments = call.get("arguments").or_else(|| call.get("parameters"))?;
            Some(ToolCall { id: String::new(), name: call["name"].as_str()?.to_string(), arguments: arguments.to_string() })
        })
        .collect();
    (!calls.is_empty()).then_some(calls)
}

async fn read_head<R: AsyncRead + Unpin>(reader: &mut BufReader<R>) -> Result<(u16, bool)> {
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Err(anyhow!(ENDED));
    }
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| anyhow!("Malformed response from the local model"))?;
    let mut chunked = false;
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 || line.trim().is_empty() {
            return Ok((status, chunked));
        }
        let header = line.to_ascii_lowercase();
        chunked |= header.starts_with("transfer-encoding:") && header.contains("chunked");
    }
}

/// The answer's body, a line at a time, with the chunk sizes taken out.
struct Body<R> {
    reader: BufReader<R>,
    chunked: bool,
    /// Bytes left in this chunk.
    left: usize,
    ended: bool,
}

impl<R: AsyncRead + Unpin> Body<R> {
    async fn byte(&mut self) -> Result<Option<u8>> {
        if self.ended {
            return Ok(None);
        }
        if self.chunked && self.left == 0 {
            let mut size = String::new();
            // The line end after the last chunk comes first.
            while size.trim().is_empty() {
                size.clear();
                // A whole answer ends with an empty chunk.
                if self.reader.read_line(&mut size).await? == 0 {
                    return Err(anyhow!(ENDED));
                }
            }
            let digits = size.trim().split(';').next().unwrap_or_default();
            self.left = usize::from_str_radix(digits, 16).map_err(|_| anyhow!("Malformed response from the local model"))?;
            if self.left == 0 {
                self.ended = true;
                return Ok(None);
            }
        }
        let mut byte = [0u8; 1];
        if self.reader.read(&mut byte).await? == 0 {
            if self.chunked {
                return Err(anyhow!(ENDED));
            }
            self.ended = true;
            return Ok(None);
        }
        self.left = self.left.saturating_sub(1);
        Ok(Some(byte[0]))
    }

    async fn line(&mut self) -> Result<Option<String>> {
        let mut line = Vec::new();
        while let Some(byte) = self.byte().await? {
            if byte == b'\n' {
                return Ok(Some(String::from_utf8_lossy(&line).trim_end().to_string()));
            }
            line.push(byte);
        }
        Ok((!line.is_empty()).then(|| String::from_utf8_lossy(&line).trim_end().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(pieces: &[&str]) -> Vec<u8> {
        let mut answer = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for piece in pieces {
            answer.extend(format!("{:x}\r\n{piece}\r\n", piece.len()).bytes());
        }
        answer.extend(b"0\r\n\r\n");
        answer
    }

    fn read(answer: Vec<u8>) -> (Result<Turn>, String) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut heard = String::new();
        let (_keep, mut stopping) = watch::channel(false);
        let turn = runtime.block_on(read_answer(BufReader::new(answer.as_slice()), &mut stopping, &mut |text: &str, thought: bool| {
            if !thought {
                heard.push_str(text)
            }
        }));
        (turn, heard)
    }

    #[test]
    fn thinking_is_kept_apart_from_the_answer() {
        let (turn, heard) = read(chunks(&[
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"3 pens cost 10, \"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"so 12 cost 40.\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"40 rupees.\"}}]}\n\ndata: [DONE]\n\n",
        ]));
        let turn = turn.unwrap();
        assert_eq!((turn.thought.as_str(), turn.text.as_str(), heard.as_str()), ("3 pens cost 10, so 12 cost 40.", "40 rupees.", "40 rupees."));
        let asked = request(&[], &[], 500, 1024);
        assert_eq!((asked["max_tokens"].as_u64(), asked["thinking_budget_tokens"].as_u64()), (Some(1524), Some(1024)));
        assert_eq!(asked["chat_template_kwargs"]["enable_thinking"], true);
        assert!(request(&[], &[], 500, 0).get("thinking_budget_tokens").is_none());
    }

    #[test]
    fn an_answer_is_put_together_from_its_pieces() {
        // Cut in the middle of a line, as a network does.
        let (turn, heard) = read(chunks(&[
            "data: {\"choices\":[{\"delta\":{\"content\":\"नम\"}}]}\n\nda",
            "ta: {\"choices\":[{\"delta\":{\"content\":\"स्ते\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\n",
            "data: {\"choices\":[],\"usage\":{\"total_tokens\":42}}\n\ndata: [DONE]\n\n",
        ]));
        let turn = turn.unwrap();
        assert!(turn.cut);
        assert_eq!((turn.text.as_str(), turn.used, heard.as_str()), ("नमस्ते", 42, "नमस्ते"));
        assert!(turn.calls.is_empty() && !turn.stopped);
    }

    #[test]
    fn a_tool_call_is_put_together_from_its_pieces() {
        let (turn, _) = read(chunks(&[
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"pa\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"th\\\":\\\"x\\\"}\"}}]}}]}\n\ndata: [DONE]\n\n",
        ]));
        let call = ToolCall { id: "a".into(), name: "read_file".into(), arguments: "{\"path\":\"x\"}".into() };
        assert_eq!(turn.unwrap().calls, [call]);
    }

    #[test]
    fn what_the_server_refuses_is_said() {
        let body = "{\"error\":{\"message\":\"the request exceeds the available context size\"}}";
        let (turn, _) = read(format!("HTTP/1.1 400 Bad Request\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes());
        assert!(turn.unwrap_err().to_string().contains("too long"));
    }

    #[test]
    fn an_answer_that_breaks_off_is_not_taken_for_a_whole_one() {
        let whole = chunks(&["data: {\"choices\":[{\"delta\":{\"content\":\"Half an\"}}]}\n\n"]);
        let head = whole.iter().position(|&byte| byte == b'{').unwrap() - "data: ".len();
        // Before anything, before the first piece, within one, and after one.
        for length in [0, head - 4, head + 20, whole.len() - "0\r\n\r\n".len()] {
            assert_eq!(read(whole[..length].to_vec()).0.unwrap_err().to_string(), ENDED, "{length} bytes");
        }
    }

    #[test]
    fn a_call_it_has_no_tool_for_is_not_shown_as_an_answer() {
        let piece = "data: {\"choices\":[{\"delta\":{\"content\":\"I look. <|tool_call>call:open_page{}<tool_call|>\"}}]}\n\n";
        assert_eq!(read(chunks(&[piece, "data: [DONE]\n\n"])).0.unwrap().text, "I look.");
    }

    #[test]
    fn a_call_written_as_text_is_still_a_call() {
        let calls = calls_in_text("<tool_call>\n{\"name\": \"list_files\", \"arguments\": {}}\n</tool_call>").unwrap();
        assert_eq!((calls[0].name.as_str(), calls[0].arguments.as_str()), ("list_files", "{}"));
        assert_eq!(calls_in_text("{\"a\": 1}"), None);
        assert_eq!(calls_in_text("Just words."), None);
        let fenced = calls_in_text("```json\n{\"name\": \"look_at_computer\", \"arguments\": {\"topic\": \"disk\"}}\n```").unwrap();
        assert_eq!(fenced[0].name, "look_at_computer");
    }
}
