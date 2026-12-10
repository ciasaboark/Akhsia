//! Azure OpenAI, over the Responses API of a resource the user has in Azure. The same requests and answers as OpenAI's,
//! with the key sent in an `api-key` header and each request naming a deployment, which the user set up in Azure. A
//! deployment's model is told to the adapter by the user, as Azure does not say it over a key. Nothing is stored on
//! Azure's side: the whole conversation is sent each time.
//!
//! What this adapter relies on is recorded in the tests, which run against a fake server: the path
//! `/openai/v1/responses`, no `api-version`, the `api-key` header, the deployment name as `model`, and `store: false`.

use async_trait::async_trait;

use super::openai::{self, Auth};
use crate::connection::{Deployment, Secret};
use crate::error::{ErrorKind, ProviderError};
use crate::http::{self, Lines};
use crate::model::Message;
use crate::provider::{EventSink, ModelInfo, Provider, Request, Response};

/// Asked of a deployment when it is tested: a question with a one-word answer, so that the test costs very few tokens.
const TEST_INSTRUCTIONS: &str = "Reply briefly.";
const TEST_QUESTION: &str = "Reply with the word OK.";

pub struct AzureOpenAi {
    /// The address of the resource, without the API path.
    resource: String,
    deployments: Vec<Deployment>,
    key: Secret,
    /// Off only for the tests, which talk to a plain-HTTP fake server.
    require_https: bool,
}

/// What the deployments are offered as: each under its own name, with what its model can do.
pub fn models_of(deployments: &[Deployment]) -> Vec<ModelInfo> {
    deployments
        .iter()
        .filter(|deployment| !deployment.name.trim().is_empty())
        .map(|deployment| {
            let mut info = openai::model_info(&deployment.model, &deployment.name);
            info.id = deployment.name.clone();
            info
        })
        .collect()
}

/// The address of the resource. The address may be given with the API path added, as Azure shows it, or without.
pub(crate) fn resource_of(url: &str) -> String {
    let base = super::base(Some(url), "");
    base.strip_suffix("/openai/v1").unwrap_or(&base).trim_end_matches('/').to_owned()
}

impl AzureOpenAi {
    pub fn new(url: &str, deployments: Vec<Deployment>, key: Secret) -> Self {
        Self { resource: resource_of(url), deployments, key, require_https: true }
    }

    #[cfg(test)]
    fn without_https(url: &str, deployments: Vec<Deployment>, key: Secret) -> Self {
        Self { require_https: false, ..Self::new(url, deployments, key) }
    }

    fn request(&self, method: reqwest::Method, path: &str) -> Result<reqwest::RequestBuilder, ProviderError> {
        // The key goes to this address, so it is never sent over anything less secure.
        if self.require_https && !self.resource.starts_with("https://") {
            return Err(ProviderError::new(ErrorKind::Rejected, "The resource address must start with https://.", &[]));
        }
        Ok(http::client()?
            .request(method, format!("{}/openai/v1{path}", self.resource))
            .header("api-key", self.key.expose())
            .header("content-type", "application/json"))
    }

    /// Names the resource as well as the deployment, so that saved reasoning never goes to another one.
    fn origin_of(&self, deployment: &str) -> String {
        format!("azure_openai:{}:{deployment}", self.resource)
    }
}

#[async_trait]
impl Provider for AzureOpenAi {
    fn origin(&self) -> String {
        format!("azure_openai:{}", self.resource)
    }

    /// The deployments the user named. Azure does not list them over a key, so nothing is asked of the server.
    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        Ok(models_of(&self.deployments))
    }

    /// Sends one very small request to the first deployment, so that the address, the key and the deployment are all
    /// checked, and then offers the deployments as `list_models` does.
    async fn test(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let models = self.list_models().await?;
        let Some(first) = models.first() else {
            return Err(ProviderError::new(ErrorKind::Rejected, "Add a deployment first.", &[]));
        };
        let request = Request {
            model: first.id.clone(),
            system: TEST_INSTRUCTIONS.to_owned(),
            messages: vec![Message::user(TEST_QUESTION)],
            tools: Vec::new(),
            reasoning: None,
            show_thinking: false,
            model_info: None,
        };
        self.stream(request, &mut |_| {}).await?;
        Ok(models)
    }

    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
        let secrets = [self.key.expose()];
        let origin = self.origin_of(&request.model);
        let call = self.request(reqwest::Method::POST, "/responses")?.body(openai::body(&request, &origin, Auth::AzureKey).to_string());
        let lines = Lines::new(http::send(call, &secrets).await?);
        openai::answer(lines, origin, &secrets, events).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use crate::connection::Secret;
    use crate::model::StopReason;
    use crate::provider::ToolDefinition;
    use crate::providers::fake_server::{Answer, FakeServer};

    fn deployment(name: &str, model: &str) -> Deployment {
        Deployment { name: name.into(), model: model.into() }
    }

    fn request(model: &str) -> Request {
        Request {
            model: model.into(),
            system: "sys".into(),
            messages: vec![Message::user("hi")],
            tools: vec![ToolDefinition { name: "list_queries".into(), description: "d".into(), input_schema: json!({"type": "object"}) }],
            reasoning: None,
            show_thinking: false,
            model_info: None,
        }
    }

    fn completed() -> Value {
        json!({"type": "response.completed", "response": {"usage": {"input_tokens": 10, "output_tokens": 2}}})
    }

    /// The address with the API path added, or not, both reach the same place.
    #[test]
    fn the_address_may_be_given_with_or_without_the_api_path() {
        for given in ["https://acme.openai.azure.com", "https://acme.openai.azure.com/", "https://acme.openai.azure.com/openai/v1/", "https://acme.openai.azure.com/openai/v1"] {
            assert_eq!(resource_of(given), "https://acme.openai.azure.com", "{given}");
        }
        assert_eq!(resource_of("https://acme.services.ai.azure.com/openai/v1/"), "https://acme.services.ai.azure.com");
    }

    /// The requests Azure's documentation shows: this path, the key in the `api-key` header, no `api-version`, the
    /// deployment's name as the model, and nothing stored on Azure's side.
    #[tokio::test]
    async fn a_request_goes_to_the_v1_responses_path_with_the_deployment_and_the_key_header() {
        let server = FakeServer::start(vec![Answer::events(&[
            json!({"type": "response.output_text.delta", "delta": "Hi"}),
            json!({"type": "response.output_item.done", "item": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Hi"}]}}),
            completed(),
        ])])
        .await;
        let provider = AzureOpenAi::without_https(&server.url, vec![deployment("prod-mini", "gpt-5-mini")], Secret::new("azure-key-value"));
        let response = provider.stream(request("prod-mini"), &mut |_| {}).await.unwrap();
        assert_eq!(response.stop, StopReason::Finished);
        let sent = &server.received()[0];
        assert_eq!(sent.path(), "/openai/v1/responses");
        assert_eq!(sent.query(), None, "no api-version is sent on the v1 path");
        assert_eq!(sent.header("api-key").as_deref(), Some("azure-key-value"));
        assert_eq!(sent.header("authorization"), None, "the key is not sent as a bearer token");
        assert_eq!(sent.body["model"], "prod-mini");
        assert_eq!(sent.body["store"], false);
        assert_eq!(sent.body["stream"], true);
        assert!(sent.body.get("parallel_tool_calls").is_none(), "not in Azure's documented parameters");
    }

    /// Azure's list of parameters, as far as this adapter sends them, is exercised with tools: a function tool with
    /// its schema, and the reasoning fields only for a model that reasons.
    #[tokio::test]
    async fn tools_are_sent_as_functions_and_reasoning_is_asked_for_only_by_a_reasoning_model() {
        let server = FakeServer::start(vec![Answer::events(&[completed()]), Answer::events(&[completed()])]).await;
        let provider = AzureOpenAi::without_https(&server.url, vec![deployment("a", "gpt-5-mini")], Secret::new("k"));
        provider.stream(request("a"), &mut |_| {}).await.unwrap();
        let tool = &server.received()[0].body["tools"][0];
        assert_eq!(tool["type"], "function");
        assert_eq!(tool["name"], "list_queries");
        assert!(server.received()[0].body.get("reasoning").is_none(), "no reasoning level was asked for");

        let mut asked = request("a");
        asked.reasoning = Some(crate::model::ReasoningLevel::Low);
        asked.model_info = Some(openai::model_info("gpt-5-mini", "a"));
        provider.stream(asked, &mut |_| {}).await.unwrap();
        let body = &server.received()[1].body;
        assert_eq!(body["reasoning"]["effort"], "low");
        assert_eq!(body["include"][0], "reasoning.encrypted_content");
    }

    #[tokio::test]
    async fn a_deployment_is_listed_under_its_own_name_with_its_models_abilities() {
        let provider = AzureOpenAi::new("https://acme.openai.azure.com", vec![deployment("prod-mini", "gpt-5-mini"), deployment("plain", "gpt-4o")], Secret::default());
        let models = provider.list_models().await.unwrap();
        assert_eq!(models.iter().map(|model| model.id.as_str()).collect::<Vec<_>>(), ["prod-mini", "plain"]);
        assert!(!models[0].reasoning_levels.is_empty(), "a gpt-5 model reasons");
        assert!(models[1].reasoning_levels.is_empty(), "a gpt-4o model does not");
    }

    /// Listing spends nothing, so it asks the server for nothing at all: the fake server takes no request.
    #[tokio::test]
    async fn listing_the_deployments_asks_the_server_for_nothing() {
        let server = FakeServer::start(vec![]).await;
        let provider = AzureOpenAi::without_https(&server.url, vec![deployment("a", "gpt-5")], Secret::new("k"));
        provider.list_models().await.unwrap();
        assert!(server.received().is_empty());
    }

    /// Testing sends one small request to the first deployment, and nothing else.
    #[tokio::test]
    async fn testing_sends_one_small_request_to_the_first_deployment() {
        let server = FakeServer::start(vec![Answer::events(&[completed()])]).await;
        let provider = AzureOpenAi::without_https(&server.url, vec![deployment("first", "gpt-4o"), deployment("second", "gpt-5")], Secret::new("k"));
        let models = provider.test().await.unwrap();
        assert_eq!(models.len(), 2);
        let sent = server.received();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].body["model"], "first");
        assert_eq!(sent[0].body["instructions"], TEST_INSTRUCTIONS);
        assert!(sent[0].body.get("tools").is_none());
        assert_eq!(sent[0].body["input"][0]["content"], TEST_QUESTION);
    }

    #[tokio::test]
    async fn testing_without_a_deployment_says_so_and_sends_nothing() {
        let server = FakeServer::start(vec![]).await;
        let provider = AzureOpenAi::without_https(&server.url, Vec::new(), Secret::new("k"));
        let error = provider.test().await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Rejected);
        assert!(server.received().is_empty());
    }

    /// The key goes only to a secure address, whatever the connection was saved with.
    #[tokio::test]
    async fn an_address_that_is_not_secure_is_refused_before_anything_is_sent() {
        let server = FakeServer::start(vec![]).await;
        let provider = AzureOpenAi::new(&server.url, vec![deployment("a", "gpt-5")], Secret::new("k"));
        let error = provider.test().await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Rejected);
        assert!(error.to_string().contains("https://"));
        assert!(server.received().is_empty());
    }

    /// A blocked request comes back as a 400 whose code is `content_filter`; the message Azure gives is shown.
    #[tokio::test]
    async fn a_request_blocked_by_content_filtering_is_a_rejection_with_the_message() {
        let server = FakeServer::start(vec![Answer::status(
            400,
            json!({"error": {"code": "content_filter", "message": "The prompt was filtered by the content management policy."}}),
        )])
        .await;
        let provider = AzureOpenAi::without_https(&server.url, vec![deployment("a", "gpt-5")], Secret::new("k"));
        let error = provider.stream(request("a"), &mut |_| {}).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Rejected);
        assert!(error.to_string().contains("content management policy"), "{error}");
    }

    /// An answer that stops because its output was filtered is a refusal, as in OpenAI's responses.
    #[tokio::test]
    async fn an_answer_cut_by_content_filtering_is_a_refusal() {
        let server = FakeServer::start(vec![Answer::events(&[json!({"type": "response.incomplete", "response": {"incomplete_details": {"reason": "content_filter"}, "usage": {"input_tokens": 1, "output_tokens": 0}}})])]).await;
        let provider = AzureOpenAi::without_https(&server.url, vec![deployment("a", "gpt-5")], Secret::new("k"));
        assert_eq!(provider.stream(request("a"), &mut |_| {}).await.unwrap().stop, StopReason::Refused);
    }

    /// The same resource gives the same origin, and another resource or deployment does not.
    #[test]
    fn saved_reasoning_stays_with_its_resource_and_deployment() {
        let one = AzureOpenAi::new("https://one.openai.azure.com", Vec::new(), Secret::default());
        let two = AzureOpenAi::new("https://two.openai.azure.com", Vec::new(), Secret::default());
        assert_eq!(one.origin_of("a"), one.origin_of("a"));
        assert_ne!(one.origin_of("a"), two.origin_of("a"));
        assert_ne!(one.origin_of("a"), one.origin_of("b"));
        assert_ne!(one.origin(), two.origin());
    }
}
