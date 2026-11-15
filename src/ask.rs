//! The kit every part that asks a model shares: the request for one schema-shaped answer, the
//! call that makes it and counts what it spent, the pieces an answer format is built from
//! (`schema`) and the generous reading of what comes back (`wire`). The map agent, the experts,
//! the listener, the file reader and the knowledge base all ask through here; what each asks,
//! and what it makes of the answer, is its own.
use openrouter_rs::{
    api::chat::{ChatCompletionRequest, Message},
    types::ResponseFormat,
};
use serde_json::json;
use std::fmt::Write;
use std::time::Duration;

pub mod schema;
pub mod wire;

/// What a piece of work spent on models: its calls, their tokens and cost, and how long it
/// took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub calls: u32,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cost: f64,
    pub elapsed: Duration,
}
impl Usage {
    /// "3 model calls and 5210 tokens, $0.0041".
    pub fn spent(&self) -> String {
        let tokens = self.prompt_tokens + self.completion_tokens;
        let calls = if self.calls == 1 { "call" } else { "calls" };
        let mut spent = format!("{} model {calls} and {tokens} tokens", self.calls);
        if self.cost > 0.0 {
            let _ = write!(spent, ", ${:.4}", self.cost);
        }
        spent
    }
}

/// A request for one schema-shaped answer. `sort` is what the provider is chosen for.
pub fn structured(
    model: &str,
    effort: &str,
    sort: &str,
    name: &str,
    schema: serde_json::Value,
    messages: Vec<Message>,
    budget: u32,
) -> Result<ChatCompletionRequest, String> {
    let provider = serde_json::from_value(json!({"sort":sort,"require_parameters":true}))
        .map_err(|_| "Invalid provider configuration")?;
    let mut builder = ChatCompletionRequest::builder();
    builder
        .model(model)
        .messages(messages)
        .max_tokens(budget)
        .provider(provider)
        .response_format(ResponseFormat::json_schema(name, true, schema));
    // "off" turns reasoning off; an empty effort leaves the model's own default alone.
    if !effort.is_empty() {
        let reasoning = if effort == "off" {
            json!({"enabled":false})
        } else {
            json!({"effort":effort})
        };
        builder.reasoning(
            serde_json::from_value(reasoning).map_err(|_| "Invalid reasoning configuration")?,
        );
    }
    builder
        .build()
        .map_err(|_| "Could not build OpenRouter request".into())
}

/// Make one request and give back the answer's text, waiting no longer than `patience` and
/// adding what the call spent to `usage`. Every failure is said in the map agent's name,
/// whoever asked: callers and tests match on these words, and an expert puts its own name in
/// (`crate::expert::turn::reword`).
pub async fn call(
    client: &openrouter_rs::OpenRouterClient,
    request: &ChatCompletionRequest,
    patience: Duration,
    usage: &mut Usage,
) -> Result<String, String> {
    let response = tokio::time::timeout(patience, client.chat().create(request))
        .await
        .map_err(|_| "The map agent timed out; your map is safe")?
        // Provider error bodies can echo private prompts; do not put them in UI/logs.
        .map_err(|_| "The map agent is unavailable; check key, credits and model availability")?;
    usage.calls += 1;
    if let Some(spent) = &response.usage {
        usage.prompt_tokens += u64::from(spent.prompt_tokens);
        usage.completion_tokens += u64::from(spent.completion_tokens);
        usage.cost += spent.cost.unwrap_or(0.0);
    }
    let choice = response
        .choices
        .first()
        .ok_or("The map agent returned no result")?;
    if choice.finish_reason().is_some_and(|r| r.as_str() != "stop") {
        return Err("The map agent returned an incomplete result".into());
    }
    let raw = choice.content().ok_or("The map agent returned no text")?;
    if raw.len() > 256 * 1024 {
        return Err("The map agent's result is too large".into());
    }
    Ok(raw.to_owned())
}
