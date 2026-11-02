//! Enquadramento: 4 bytes (u32 little-endian) de tamanho + JSON. Tamanho máximo fixo.

use serde::{de::DeserializeOwned, Serialize};
use std::io::{Read, Write};
use thiserror::Error;

/// Teto de uma mensagem. Planos reais são pequenos; um tamanho maior é abuso ou erro.
pub const MAX_FRAME_BYTES: u32 = 1024 * 1024;

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("falha de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("mensagem maior que o limite de {MAX_FRAME_BYTES} bytes")]
    TooLarge,
    #[error("mensagem inválida: {0}")]
    Invalid(#[from] serde_json::Error),
}

pub fn write_frame<W: Write, T: Serialize>(out: &mut W, value: &T) -> Result<(), FrameError> {
    let body = serde_json::to_vec(value)?;
    let len = u32::try_from(body.len()).map_err(|_| FrameError::TooLarge)?;
    if len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    out.write_all(&len.to_le_bytes())?;
    out.write_all(&body)?;
    out.flush()?;
    Ok(())
}

pub fn read_frame<R: Read, T: DeserializeOwned>(input: &mut R) -> Result<T, FrameError> {
    let mut len_bytes = [0u8; 4];
    input.read_exact(&mut len_bytes)?;
    let len = u32::from_le_bytes(len_bytes);
    // Checa o tamanho ANTES de alocar.
    if len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    let mut body = vec![0u8; len as usize];
    input.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Response;

    #[test]
    fn roundtrip() {
        let msg = Response::Rejected {
            plan_id: None,
            reason: crate::protocol::RejectReason::Malformed,
        };
        let mut buf = Vec::new();
        write_frame(&mut buf, &msg).unwrap_or_else(|_| unreachable!());
        let back: Response = read_frame(&mut buf.as_slice()).unwrap_or_else(|_| unreachable!());
        assert_eq!(back, msg);
    }

    #[test]
    fn oversized_length_is_rejected_before_allocation() {
        let mut data = (MAX_FRAME_BYTES + 1).to_le_bytes().to_vec();
        data.extend_from_slice(b"{}");
        let r: Result<Response, _> = read_frame(&mut data.as_slice());
        assert!(matches!(r, Err(FrameError::TooLarge)));
    }

    #[test]
    fn truncated_body_is_an_io_error() {
        let mut data = 10u32.to_le_bytes().to_vec();
        data.extend_from_slice(b"{}");
        let r: Result<Response, _> = read_frame(&mut data.as_slice());
        assert!(matches!(r, Err(FrameError::Io(_))));
    }

    #[test]
    fn garbage_is_invalid() {
        let mut data = 3u32.to_le_bytes().to_vec();
        data.extend_from_slice(b"xyz");
        let r: Result<Response, _> = read_frame(&mut data.as_slice());
        assert!(matches!(r, Err(FrameError::Invalid(_))));
    }
}
