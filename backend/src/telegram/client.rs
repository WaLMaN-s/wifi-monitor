use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone)]
pub struct TelegramClient {
    token: String,
    http: Client,
}

#[derive(Debug, Deserialize)]
struct TgApiResp<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TgUpdate {
    pub update_id: i64,
    pub message: Option<TgMessage>,
    pub callback_query: Option<TgCallbackQuery>,
}

#[derive(Debug, Deserialize)]
pub struct TgMessage {
    pub message_id: Option<i64>,
    pub chat: TgChat,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TgChat {
    pub id: i64,
}

#[derive(Debug, Deserialize)]
pub struct TgCallbackQuery {
    pub id: String,
    pub message: Option<TgMessage>,
    pub data: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InlineKeyboardMarkup {
    pub inline_keyboard: Vec<Vec<InlineKeyboardButton>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InlineKeyboardButton {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callback_data: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize)]
pub struct ReplyKeyboardMarkup {
    pub keyboard: Vec<Vec<KeyboardButton>>,
    pub resize_keyboard: bool,
    pub is_persistent: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize)]
pub struct KeyboardButton {
    pub text: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ReplyMarkup {
    Inline(InlineKeyboardMarkup),
    Reply(ReplyKeyboardMarkup),
}

#[derive(Debug, Clone, Serialize)]
pub struct BotCommand {
    pub command: String,
    pub description: String,
}

impl TelegramClient {
    pub fn new(token: &str) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(35))
            .build()?;
        Ok(Self {
            token: token.trim().to_string(),
            http,
        })
    }

    pub fn is_configured(&self) -> bool {
        !self.token.is_empty()
    }

    fn url(&self, method: &str) -> String {
        format!("https://api.telegram.org/bot{}/{}", self.token, method)
    }

    pub async fn send_message(
        &self,
        chat_id: i64,
        text: &str,
        reply_markup: Option<ReplyMarkup>,
    ) -> Result<()> {
        if !self.is_configured() {
            return Ok(());
        }
        let mut body = serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "HTML",
            "disable_web_page_preview": true
        });
        if let Some(rm) = reply_markup {
            body["reply_markup"] = serde_json::to_value(rm)?;
        }
        let resp = self
            .http
            .post(self.url("sendMessage"))
            .json(&body)
            .send()
            .await?;
        let parsed: TgApiResp<serde_json::Value> = resp.json().await?;
        if !parsed.ok {
            anyhow::bail!(
                "Telegram sendMessage gagal: {}",
                parsed
                    .description
                    .unwrap_or_else(|| "unknown error".to_string())
            );
        }
        Ok(())
    }

    pub async fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
        keyboard: Option<InlineKeyboardMarkup>,
    ) -> Result<()> {
        if !self.is_configured() {
            return Ok(());
        }
        let mut body = serde_json::json!({
            "chat_id": chat_id,
            "message_id": message_id,
            "text": text,
            "parse_mode": "HTML",
            "disable_web_page_preview": true
        });
        if let Some(kb) = keyboard {
            body["reply_markup"] = serde_json::to_value(kb)?;
        }
        let resp = self
            .http
            .post(self.url("editMessageText"))
            .json(&body)
            .send()
            .await?;
        let parsed: TgApiResp<serde_json::Value> = resp.json().await?;
        if !parsed.ok {
            let desc = parsed
                .description
                .unwrap_or_else(|| "unknown error".to_string());
            if desc.to_ascii_lowercase().contains("message is not modified") {
                return Ok(());
            }
            anyhow::bail!("Telegram editMessageText gagal: {}", desc);
        }
        Ok(())
    }

    pub async fn set_my_commands(&self, commands: &[BotCommand]) -> Result<()> {
        if !self.is_configured() {
            return Ok(());
        }
        let body = serde_json::json!({
            "commands": commands
        });
        let resp = self
            .http
            .post(self.url("setMyCommands"))
            .json(&body)
            .send()
            .await?;
        let parsed: TgApiResp<serde_json::Value> = resp.json().await?;
        if !parsed.ok {
            anyhow::bail!(
                "Telegram setMyCommands gagal: {}",
                parsed
                    .description
                    .unwrap_or_else(|| "unknown error".to_string())
            );
        }
        Ok(())
    }

    pub async fn answer_callback(&self, callback_id: &str, text: &str) -> Result<()> {
        if !self.is_configured() {
            return Ok(());
        }
        let body = serde_json::json!({
            "callback_query_id": callback_id,
            "text": text,
            "show_alert": false
        });
        let _ = self
            .http
            .post(self.url("answerCallbackQuery"))
            .json(&body)
            .send()
            .await?;
        Ok(())
    }

    pub async fn get_updates(&self, offset: i64) -> Result<Vec<TgUpdate>> {
        if !self.is_configured() {
            return Ok(Vec::new());
        }
        let body = serde_json::json!({
            "offset": offset,
            "timeout": 25,
            "allowed_updates": ["message", "callback_query"]
        });
        let resp = self
            .http
            .post(self.url("getUpdates"))
            .json(&body)
            .send()
            .await?;
        let parsed: TgApiResp<Vec<TgUpdate>> = resp.json().await?;
        if !parsed.ok {
            anyhow::bail!(
                "Telegram getUpdates gagal: {}",
                parsed
                    .description
                    .unwrap_or_else(|| "unknown error".to_string())
            );
        }
        Ok(parsed.result.unwrap_or_default())
    }
}
