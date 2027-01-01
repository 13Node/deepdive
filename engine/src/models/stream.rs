// SPDX-License-Identifier: AGPL-3.0-only
use super::{Provider, Result, Settings, Value};
use std::io::BufRead;

impl Settings {
    pub(super) fn read_stream(
        &self,
        reader: impl BufRead,
        mut emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        let mut reply = String::new();
        let mut complete = false;
        for line in reader.lines() {
            let line = line?;
            let data = if self.provider == Provider::Ollama {
                line.trim()
            } else if let Some(data) = line.strip_prefix("data:") {
                data.trim()
            } else {
                continue;
            };
            if data.is_empty() {
                continue;
            }
            if self.provider == Provider::DeepSeek && data == "[DONE]" {
                complete = true;
                break;
            }
            let event: Value = serde_json::from_str(data)?;
            let kind = event["type"].as_str().unwrap_or_default();
            if !event["error"].is_null()
                || matches!(kind, "error" | "response.failed" | "response.incomplete")
            {
                return Err("El proveedor interrumpió la respuesta.".into());
            }
            let delta = match self.provider {
                Provider::Ollama => {
                    complete = event["done"] == true;
                    event["message"]["content"].as_str()
                }
                Provider::DeepSeek => event["choices"][0]["delta"]["content"].as_str(),
                Provider::Anthropic => {
                    complete = kind == "message_stop";
                    match kind {
                        "content_block_delta" if event["delta"]["type"] == "text_delta" => {
                            event["delta"]["text"].as_str()
                        }
                        "content_block_start" if event["content_block"]["type"] == "text" => {
                            event["content_block"]["text"].as_str()
                        }
                        _ => None,
                    }
                }
                Provider::OpenAI | Provider::ChatGPT => {
                    complete = kind == "response.completed";
                    match kind {
                        "response.output_text.delta" => event["delta"].as_str(),
                        "response.completed" if reply.is_empty() => self.text(&event["response"]),
                        _ => None,
                    }
                }
            };
            if let Some(text) = delta.filter(|s| !s.is_empty()) {
                emit(text)?;
                reply.push_str(text);
            }
            if complete {
                break;
            }
        }
        if !complete || reply.trim().is_empty() {
            return Err("Respuesta incompleta o vacía.".into());
        }
        Ok(reply.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{STANDARD, prepare_image};
    use super::*;
    use base64::Engine;
    fn read(provider: Provider, s: &str) -> Result<String> {
        let settings = Settings {
            provider,
            key: String::new(),
            model: String::new(),
            endpoint: "http://localhost".parse()?,
        };
        let mut seen = Vec::new();
        let result = settings.read_stream(s.as_bytes(), |delta| {
            seen.push(delta.to_owned());
            Ok(())
        })?;
        assert_eq!(seen.concat(), result);
        Ok(result)
    }
    #[test]
    fn streams_visible_text_only() {
        let responses = r#"data: {"type":"response.reasoning.delta","delta":"hidden"}
data: {"type":"response.output_text.delta","delta":"sí"}
data: {"type":"response.completed"}
"#;
        for (provider, s) in [
            (Provider::ChatGPT, responses),
            (Provider::OpenAI, responses),
            (
                Provider::DeepSeek,
                r#"data: {"choices":[{"delta":{"reasoning_content":"hidden","content":"sí"}}]}
data: [DONE]
"#,
            ),
            (
                Provider::Anthropic,
                r#"event: content_block_delta
data: {"type":"content_block_delta","delta":{"type":"text_delta","text":"sí"}}
data: {"type":"message_stop"}
"#,
            ),
            (
                Provider::Ollama,
                r#"{"message":{"content":"s"},"done":false}
{"message":{"content":"í"},"done":true}
"#,
            ),
        ] {
            assert_eq!(read(provider, s).unwrap(), "sí");
        }
    }
    #[test]
    fn rejects_interrupted_streams() {
        assert!(read(Provider::Ollama, r#"{"message":{"content":"partial"}}"#).is_err());
        assert!(read(Provider::OpenAI, r#"data: {"type":"response.failed"}"#).is_err());
    }
    #[test]
    fn native_jpeg_passes_through_unchanged() {
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 85)
            .encode_image(&image::RgbImage::new(1200, 16))
            .unwrap();
        let encoded = STANDARD.encode(&data);
        assert_eq!(prepare_image(encoded.clone()).unwrap(), encoded);
        data.pop();
        assert!(prepare_image(STANDARD.encode(data)).is_err());
        assert!(prepare_image("invalid".into()).is_err());
    }
}
