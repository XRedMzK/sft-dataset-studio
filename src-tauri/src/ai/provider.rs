use reqwest::{Client, Url, header::HeaderValue, redirect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, net::IpAddr, time::Duration};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Api {
    Openai,
    Llama,
    Ollama,
    Http,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub endpoint: String,
    pub api: Api,
    pub model_id: String,
    pub timeout_ms: u64,
    pub max_tokens: u32,
    pub temperature: f64,
    pub top_p: f64,
    pub extra: BTreeMap<String, Value>,
}

// Never serialize credentials or native errors, including errors embedding a URL.
pub type Secret = Zeroizing<String>;
#[derive(Debug)]
pub struct Failure {
    pub code: &'static str,
    pub retry: bool,
    pub wait: u64,
}
impl Failure {
    fn invalid() -> Self {
        Self {
            code: "invalidResponse",
            retry: true,
            wait: 0,
        }
    }
    fn network(e: reqwest::Error) -> Self {
        Self {
            code: if e.is_timeout() { "timeout" } else { "network" },
            retry: true,
            wait: 0,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Output {
    pub text: String,
    pub tokens: Option<u64>,
    pub usd: Option<f64>,
}

// Reject common pasted credentials as well as an exact echo of the active key.
pub fn sensitive(text: &str, key: Option<&str>) -> bool {
    if key.is_some_and(|k| !k.is_empty() && text.contains(k)) {
        return true;
    }
    let lower = text.to_ascii_lowercase();
    let compact = lower.replace([' ', '\t', '"', '\'', '\\'], "");
    [
        "authorization:",
        "api_key:",
        "apikey:",
        "api-key:",
        "access_token:",
        "access_token=",
    ]
    .iter()
    .any(|k| compact.contains(k))
        || [
            "authorization:",
            "bearer ",
            "x-api-key",
            "api_key=",
            "api-key=",
            "apikey=",
            "-----begin private key",
            "sk-proj-",
        ]
        .iter()
        .any(|k| lower.contains(k))
        || lower
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
            .any(|w| {
                w.len() >= 16
                    && (w.starts_with("sk-") || w.starts_with("hf_") || w.starts_with("ghp_"))
            })
}
pub fn local(url: &Url) -> bool {
    url.host_str().is_some_and(|s| {
        s == "localhost"
            || s.trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    })
}
fn valid_label(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 256
        && !s.chars().any(char::is_control)
        && !sensitive(s, None)
}
impl Provider {
    pub fn validate(&self) -> Result<Url, &'static str> {
        let url = Url::parse(&self.endpoint).map_err(|_| "endpoint")?;
        if !self.endpoint.contains("://")
            || !(url.scheme() == "https" || (url.scheme() == "http" && local(&url)))
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || self.endpoint.len() > 2048
            || self.endpoint.contains(['@', '\\', '%'])
            || self.endpoint.chars().any(char::is_whitespace)
            || sensitive(&self.endpoint, None)
            || url.port() == Some(0)
        {
            return Err("endpoint");
        }
        if !valid_label(&self.name)
            || !valid_label(&self.model_id)
            || !(50..=600_000).contains(&self.timeout_ms)
            || !(1..=1_048_576).contains(&self.max_tokens)
            || !(0.0..=2.0).contains(&self.temperature)
            || !(0.0..=1.0).contains(&self.top_p)
            || self.top_p == 0.0
        {
            return Err("provider");
        }
        // Only sampling controls may be forwarded. No headers, tools, nested
        // requests, stream flags, model or output limit overrides.
        for (k, v) in &self.extra {
            let ok = match k.as_str() {
                "seed" | "top_k" | "num_ctx" | "repeat_last_n" => v.as_i64().is_some(),
                "frequency_penalty" | "presence_penalty" | "repeat_penalty" | "min_p"
                | "typical_p" | "tfs_z" => v.as_f64().is_some_and(f64::is_finite),
                "stop" => v.as_array().is_some_and(|a| {
                    a.len() <= 16
                        && a.iter().all(|v| {
                            v.as_str()
                                .is_some_and(|s| s.len() <= 128 && !sensitive(s, None))
                        })
                }),
                _ => false,
            };
            if !ok {
                return Err("parameters");
            }
        }
        Ok(url)
    }

    pub fn parameters(&self) -> Value {
        json!({"max_tokens":self.max_tokens,"temperature":self.temperature,"top_p":self.top_p,"extra":self.extra,"timeout_ms":self.timeout_ms})
    }

    pub fn route(&self, models: bool) -> Result<String, &'static str> {
        let url = self.validate()?;
        let root = url.as_str().trim_end_matches('/');
        Ok(match self.api {
            Api::Http if models => return Err("modelsUnsupported"),
            Api::Http => url.to_string(),
            Api::Ollama => format!(
                "{}/api/{}",
                root.trim_end_matches("/api/chat").trim_end_matches("/api"),
                if models { "tags" } else { "chat" }
            ),
            _ => format!(
                "{}/v1/{}",
                root.trim_end_matches("/v1/chat/completions")
                    .trim_end_matches("/v1"),
                if models { "models" } else { "chat/completions" }
            ),
        })
    }

    pub fn embedding_url(&self) -> Result<String, &'static str> {
        let url = self.validate()?;
        let base = url.as_str().trim_end_matches('/');
        Ok(match self.api {
            Api::Http => url.to_string(),
            Api::Ollama => format!(
                "{}/api/embed",
                base.trim_end_matches("/api/chat")
                    .trim_end_matches("/api/embed")
                    .trim_end_matches("/api")
            ),
            _ => format!(
                "{}/v1/embeddings",
                base.trim_end_matches("/v1/chat/completions")
                    .trim_end_matches("/v1/embeddings")
                    .trim_end_matches("/v1")
            ),
        })
    }
    pub fn body(&self, system: &str, user: &str) -> Value {
        let ollama = self.api == Api::Ollama;
        let mut body = json!({"model":self.model_id,"stream":false,
          "messages":[{"role":"system","content":system},{"role":"user","content":user}]});
        let mut params = json!(self.extra);
        params["temperature"] = json!(self.temperature);
        params["top_p"] = json!(self.top_p);
        params[if ollama { "num_predict" } else { "max_tokens" }] = json!(self.max_tokens);
        if ollama {
            body["options"] = params
        } else {
            body.as_object_mut()
                .unwrap()
                .extend(params.as_object().unwrap().clone())
        }
        body
    }
}

#[derive(Serialize)]
pub struct ModelInfo {
    id: String,
    attributes: BTreeMap<&'static str, Value>,
}

pub struct Transport {
    pub provider: Provider,
    client: Client,
    secret: Option<Secret>,
}
impl Transport {
    pub fn new(provider: Provider, secret: Option<Secret>) -> Result<Self, &'static str> {
        let url = provider.validate()?;
        let mut builder = Client::builder()
            .no_proxy()
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_millis(provider.timeout_ms));
        if url.host_str() == Some("localhost") {
            builder = builder.resolve_to_addrs(
                "localhost",
                &["127.0.0.1:0".parse().unwrap(), "[::1]:0".parse().unwrap()],
            );
        }
        Ok(Self {
            provider,
            client: builder.build().map_err(|_| "network")?,
            secret,
        })
    }
    pub fn unsafe_text(&self, text: &str) -> bool {
        sensitive(text, self.secret.as_ref().map(|k| k.as_str()))
    }
    async fn request(&self, body: Option<Value>) -> Result<Value, Failure> {
        let url = self
            .provider
            .route(body.is_none())
            .map_err(|code| Failure {
                code,
                retry: false,
                wait: 0,
            })?;
        self.request_at(url, body).await
    }
    pub async fn embedding(&self, body: Value) -> Result<Vec<f64>, Failure> {
        let url = self.provider.embedding_url().map_err(|code| Failure {
            code,
            retry: false,
            wait: 0,
        })?;
        let data = self.request_at(url, Some(body)).await?;
        let entries = if self.provider.api == Api::Ollama {
            &data["embeddings"]
        } else {
            &data["data"]
        };
        if !data["error"].is_null() || entries.as_array().is_none_or(|a| a.len() != 1) {
            return Err(Failure::invalid());
        }
        let array = if self.provider.api == Api::Ollama {
            &entries[0]
        } else {
            &entries[0]["embedding"]
        };
        let items = array
            .as_array()
            .filter(|a| (1..=8192).contains(&a.len()))
            .ok_or_else(Failure::invalid)?;
        let mut vector = items
            .iter()
            .map(|x| x.as_f64().ok_or_else(Failure::invalid))
            .collect::<Result<Vec<_>, _>>()?;
        let norm = vector.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm == 0. || !norm.is_finite() {
            return Err(Failure::invalid());
        }
        for v in &mut vector {
            *v /= norm
        }
        Ok(vector)
    }
    async fn request_at(&self, url: String, body: Option<Value>) -> Result<Value, Failure> {
        let mut req = if let Some(b) = body {
            self.client.post(url).json(&b)
        } else {
            self.client.get(url)
        };
        if let Some(key) = &self.secret {
            let mut auth =
                HeaderValue::from_str(&format!("Bearer {}", key.as_str())).map_err(|_| {
                    Failure {
                        code: "credential",
                        retry: false,
                        wait: 0,
                    }
                })?;
            auth.set_sensitive(true);
            req = req.header(reqwest::header::AUTHORIZATION, auth)
        }
        let mut res = req.send().await.map_err(Failure::network)?;
        if !res.status().is_success() {
            let status = res.status().as_u16();
            let code = match status {
                401 | 403 => "denied",
                404 => "notFound",
                408 => "timeout",
                429 => "rateLimit",
                500..=599 => "server",
                300..=399 => "redirect",
                _ => "http",
            };
            return Err(Failure {
                code,
                retry: matches!(status, 408 | 429 | 500..=599),
                wait: res
                    .headers()
                    .get("retry-after")
                    .and_then(|h| h.to_str().ok()?.parse().ok())
                    .unwrap_or(0),
            });
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(Failure::network)? {
            if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
                return Err(Failure::invalid());
            }
            bytes.extend_from_slice(&chunk)
        }
        serde_json::from_slice(&bytes).map_err(|_| Failure::invalid())
    }
    pub async fn models(&self) -> Result<Vec<ModelInfo>, Failure> {
        let data = self.request(None).await?;
        let (list, key) = if self.provider.api == Api::Ollama {
            ("models", "name")
        } else {
            ("data", "id")
        };
        let entries = data[list].as_array().ok_or_else(Failure::invalid)?;
        entries
            .iter()
            .take(2000)
            .map(|row| {
                let id = row[key]
                    .as_str()
                    .filter(|s| valid_label(s) && !self.unsafe_text(s))
                    .map(str::to_owned)
                    .ok_or_else(Failure::invalid)?;
                let mut attributes = BTreeMap::new();
                // Project a small set of model metadata, never arbitrary server fields.
                for (name, path) in [
                    ("owned_by", "/owned_by"),
                    ("created", "/created"),
                    ("size", "/size"),
                    ("format", "/details/format"),
                    ("family", "/details/family"),
                    ("parameter_size", "/details/parameter_size"),
                    ("quantization", "/details/quantization_level"),
                    ("context_length", "/meta/n_ctx_train"),
                    ("parameters", "/meta/n_params"),
                ] {
                    if let Some(v) = row.pointer(path)
                        && (v.as_str().is_some_and(valid_label)
                            || v.as_u64().is_some_and(|n| n <= 9_007_199_254_740_991))
                        && !self.unsafe_text(&v.to_string())
                    {
                        attributes.insert(name, v.clone());
                    }
                }
                Ok(ModelInfo { id, attributes })
            })
            .collect()
    }
    pub async fn generate(&self, body: Value) -> Result<Output, Failure> {
        let data = self.request(Some(body)).await?;
        let ollama = self.provider.api == Api::Ollama;
        let choice = &data["choices"][0];
        let msg = if ollama {
            &data["message"]
        } else {
            &choice["message"]
        };
        let finish = if ollama {
            &data["done_reason"]
        } else {
            &choice["finish_reason"]
        };
        if data.get("error").is_some_and(|x| !x.is_null())
            || (ollama && data["done"] != true)
            || (!finish.is_null() && finish != "stop")
            || (!msg["role"].is_null() && msg["role"] != "assistant")
            || !msg["function_call"].is_null()
            || !msg["refusal"].is_null()
            || (!msg["tool_calls"].is_null()
                && !msg["tool_calls"].as_array().is_some_and(Vec::is_empty))
        {
            return Err(Failure::invalid());
        }
        // Only the visible message is eligible. Ignore reasoning/thinking channels.
        let text = msg["content"]
            .as_str()
            .filter(|s| {
                !s.trim().is_empty()
                    && s.len() <= 1_048_576
                    && !s.contains('\0')
                    && !s.to_ascii_lowercase().contains("<think>")
                    && !s.to_ascii_lowercase().contains("</think>")
            })
            .ok_or_else(Failure::invalid)?;
        if self.unsafe_text(text) {
            return Err(Failure {
                code: "secret",
                retry: false,
                wait: 0,
            });
        }
        let tokens = if ollama {
            data["prompt_eval_count"]
                .as_u64()
                .zip(data["eval_count"].as_u64())
                .and_then(|(a, b)| a.checked_add(b))
        } else {
            data["usage"]["total_tokens"].as_u64()
        }
        .filter(|n| *n <= 9_007_199_254_740_991);
        let usd = data["usage"]["cost_usd"]
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 0.);
        Ok(Output {
            text: text.into(),
            tokens,
            usd,
        })
    }
}
