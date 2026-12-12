//! Modern Server List Ping (SLP) implementation.
//!
//! Speaks the 1.7+ protocol: a handshake with `next_state = 1`, a status
//! request and a JSON response carrying the MOTD, player counts, version and
//! favicon.

use chrono::Utc;
use nexy_core::error::{NexyError, Result};
use nexy_core::server::{Server, ServerPlayerSample, ServerStatus};
use serde::Deserialize;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::io_error;

/// Outcome of a ping, including the raw latency even when offline.
#[derive(Debug, Clone)]
pub struct PingResult {
    pub status: ServerStatus,
}

/// Pings a server by host and port.
pub fn ping(address: &str, port: u16, timeout: Duration) -> Result<ServerStatus> {
    let started = Instant::now();

    let socket = resolve(&format!("{address}:{port}"))
        .ok_or_else(|| NexyError::Other(format!("No se pudo resolver {address}:{port}")))?;

    let mut stream = TcpStream::connect_timeout(&socket, timeout)
        .map_err(|e| io_error("conexión al servidor", e))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| io_error("timeout de lectura", e))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| io_error("timeout de escritura", e))?;

    // Handshake (protocol -1 lets the server answer regardless of version).
    let mut handshake = Vec::new();
    write_varint(&mut handshake, 0x00);
    write_varint(&mut handshake, -1);
    write_string(&mut handshake, address);
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1);
    write_frame(&mut stream, &handshake)?;

    // Status request.
    let mut request = Vec::new();
    write_varint(&mut request, 0x00);
    write_frame(&mut stream, &request)?;

    let packet = read_frame(&mut stream)?;
    let mut cursor = 0usize;

    let packet_id = read_varint(&packet, &mut cursor)?;
    if packet_id != 0x00 {
        return Err(NexyError::Other(format!(
            "Respuesta de estado inesperada (id {packet_id})"
        )));
    }

    let json = read_string(&packet, &mut cursor)?;
    let latency = started.elapsed().as_millis() as u64;

    let raw: RawStatus = serde_json::from_str(&json)
        .map_err(|e| NexyError::Other(format!("Estado JSON inválido: {e}")))?;

    let motd = raw
        .description
        .as_ref()
        .map(flatten_chat)
        .unwrap_or_default();

    let samples = raw
        .players
        .as_ref()
        .and_then(|p| p.sample.as_ref())
        .map(|list| {
            list.iter()
                .map(|player| ServerPlayerSample {
                    name: player.name.clone(),
                    uuid: player.id.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(ServerStatus {
        online: true,
        motd: Some(strip_colors(&motd)),
        players_online: raw.players.as_ref().map(|p| p.online).unwrap_or(0),
        players_max: raw.players.as_ref().map(|p| p.max).unwrap_or(0),
        player_samples: samples,
        version: raw.version.as_ref().map(|v| v.name.clone()),
        protocol_version: raw.version.as_ref().map(|v| v.protocol),
        favicon: raw.favicon,
        latency_ms: latency,
        error: None,
        last_checked: Utc::now(),
    })
}

/// Pings a stored [`Server`], returning an offline status instead of an error.
pub fn ping_server(server: &Server, timeout: Duration) -> PingResult {
    match ping(&server.address, server.port, timeout) {
        Ok(status) => PingResult { status },
        Err(error) => PingResult {
            status: ServerStatus {
                online: false,
                motd: None,
                players_online: 0,
                players_max: 0,
                player_samples: Vec::new(),
                version: None,
                protocol_version: None,
                favicon: None,
                latency_ms: 0,
                error: Some(error.to_string()),
                last_checked: Utc::now(),
            },
        },
    }
}

fn resolve(address: &str) -> Option<SocketAddr> {
    address.to_socket_addrs().ok()?.next()
}

fn write_frame(stream: &mut TcpStream, payload: &[u8]) -> Result<()> {
    let mut frame = Vec::with_capacity(payload.len() + 5);
    write_varint(&mut frame, payload.len() as i32);
    frame.extend_from_slice(payload);
    stream
        .write_all(&frame)
        .map_err(|e| io_error("envío de paquete", e))
}

fn read_frame(stream: &mut TcpStream) -> Result<Vec<u8>> {
    let length = read_varint_stream(stream)?;
    if !(0..=2_097_151).contains(&length) {
        return Err(NexyError::Other(format!(
            "Longitud de paquete inválida: {length}"
        )));
    }
    let mut buffer = vec![0u8; length as usize];
    stream
        .read_exact(&mut buffer)
        .map_err(|e| io_error("lectura de paquete", e))?;
    Ok(buffer)
}

fn read_varint_stream(stream: &mut TcpStream) -> Result<i32> {
    let mut value = 0u32;
    for shift in 0..5 {
        let mut byte = [0u8; 1];
        stream
            .read_exact(&mut byte)
            .map_err(|e| io_error("lectura de varint", e))?;
        value |= ((byte[0] & 0x7f) as u32) << (7 * shift);
        if byte[0] & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(NexyError::Other("VarInt demasiado largo".into()))
}

fn write_varint(buffer: &mut Vec<u8>, value: i32) {
    let mut value = value as u32;
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        buffer.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn read_varint(buffer: &[u8], cursor: &mut usize) -> Result<i32> {
    let mut value = 0u32;
    for shift in 0..5 {
        let byte = *buffer
            .get(*cursor)
            .ok_or_else(|| NexyError::Other("VarInt truncado".into()))?;
        *cursor += 1;
        value |= ((byte & 0x7f) as u32) << (7 * shift);
        if byte & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(NexyError::Other("VarInt demasiado largo".into()))
}

fn write_string(buffer: &mut Vec<u8>, value: &str) {
    write_varint(buffer, value.len() as i32);
    buffer.extend_from_slice(value.as_bytes());
}

fn read_string(buffer: &[u8], cursor: &mut usize) -> Result<String> {
    let length = read_varint(buffer, cursor)?;
    if length < 0 {
        return Err(NexyError::Other("Cadena inválida".into()));
    }
    let end = *cursor + length as usize;
    let slice = buffer
        .get(*cursor..end)
        .ok_or_else(|| NexyError::Other("Cadena truncada".into()))?;
    *cursor = end;
    String::from_utf8(slice.to_vec()).map_err(|e| NexyError::Other(format!("UTF-8 inválido: {e}")))
}

#[derive(Debug, Deserialize)]
struct RawStatus {
    #[serde(default)]
    version: Option<RawVersion>,
    #[serde(default)]
    players: Option<RawPlayers>,
    #[serde(default)]
    description: Option<serde_json::Value>,
    #[serde(default)]
    favicon: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawVersion {
    #[serde(default)]
    name: String,
    #[serde(default)]
    protocol: i32,
}

#[derive(Debug, Deserialize)]
struct RawPlayers {
    #[serde(default)]
    max: u32,
    #[serde(default)]
    online: u32,
    #[serde(default)]
    sample: Option<Vec<RawPlayer>>,
}

#[derive(Debug, Deserialize)]
struct RawPlayer {
    #[serde(default)]
    name: String,
    #[serde(default)]
    id: Option<String>,
}

/// Flattens a chat component into plain text.
fn flatten_chat(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Array(parts) => parts.iter().map(flatten_chat).collect(),
        serde_json::Value::Object(map) => {
            let mut text = map
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(extra) = map.get("extra").and_then(|v| v.as_array()) {
                for part in extra {
                    text.push_str(&flatten_chat(part));
                }
            }
            text
        }
        _ => String::new(),
    }
}

/// Removes the `§x` formatting codes servers use in MOTDs.
fn strip_colors(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            result.push(c);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for value in [0, 1, 127, 128, 255, 300, 25565, -1] {
            let mut buffer = Vec::new();
            write_varint(&mut buffer, value);
            let mut cursor = 0;
            assert_eq!(read_varint(&buffer, &mut cursor).unwrap(), value);
        }
    }

    #[test]
    fn strips_formatting_codes() {
        assert_eq!(strip_colors("§aHola §lMundo"), "Hola Mundo");
    }
}
