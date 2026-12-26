use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Stats {
    pub calls: Mutex<Vec<(String, Value, Instant, bool)>>,
    active: AtomicUsize,
    peak: AtomicUsize,
}
pub struct Mock {
    pub url: String,
    pub stats: Arc<Stats>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Mock {
    pub fn new(script: &[u16], delay: u64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stats = Arc::new(Stats::default());
        let copy = stats.clone();
        let script = script.to_vec();
        let worker = thread::spawn(move || {
            for (index, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                if stream.peek(&mut [0u8; 1]).unwrap_or(0) == 0 {
                    break;
                }
                let state = copy.clone();
                let status = script.get(index).copied().unwrap_or(200);
                thread::spawn(move || {
                    let mut reader = BufReader::new(&stream);
                    let mut path = String::new();
                    reader.read_line(&mut path).unwrap();
                    let mut len = 0;
                    let mut auth = false;
                    for line in reader.by_ref().lines() {
                        let line = line.unwrap().to_ascii_lowercase();
                        if line.is_empty() {
                            break;
                        }
                        if let Some(n) = line.strip_prefix("content-length: ") {
                            len = n.parse().unwrap()
                        }
                        auth |= line == "authorization: bearer session-fixture-secret";
                    }
                    let mut body = vec![0; len];
                    reader.read_exact(&mut body).unwrap();
                    let data = if len == 0 {
                        Value::Null
                    } else {
                        serde_json::from_slice(&body).unwrap()
                    };
                    let n = state.active.fetch_add(1, Ordering::SeqCst) + 1;
                    state.peak.fetch_max(n, Ordering::SeqCst);
                    state
                        .calls
                        .lock()
                        .unwrap()
                        .push((path.clone(), data, Instant::now(), auth));
                    thread::sleep(Duration::from_millis(delay));
                    let mut res = if path.contains("/api/tags") {
                        json!({"models":[{"name":"mock","details":{"family":"stub","quantization_level":"Q4","unknown":"ignored"}}]})
                    } else if path.contains("/models") {
                        json!({"data":[{"id":"mock","owned_by":"local","other":"ignored"}]})
                    } else if path.contains("/api/chat") {
                        json!({"done":true,"message":{"content":"[ollama]","thinking":"[private]"},"prompt_eval_count":3,"eval_count":2})
                    } else {
                        json!({"choices":[{"message":{"content":format!("[fixture-{index}]"),"reasoning_content":"[private]"}}],"usage":{"total_tokens":9,"cost_usd":0.001}})
                    };
                    match status {
                        206 | 207 | 212 => {
                            let content = match status {
                                206 => json!({"score":84,"confidence":0.61,"explanation":"[fixture]"}),
                                207 => json!({"category":"Translation","explanation":"[label]"}),
                                _ => json!({"score":101,"confidence":1.1,"explanation":"[out of range]"}),
                            }.to_string();
                            if path.contains("/api/chat") {
                                res["message"]["content"] = json!(content)
                            } else {
                                res["choices"][0]["message"]["content"] = json!(content)
                            }
                        }
                        208..=211 => {
                            let vector = match status {
                                208 => json!([1., 0.]),
                                209 => json!([0.99, 0.01]),
                                210 => json!([0., 1.]),
                                _ => json!([0., 0.]),
                            };
                            res = if path.contains("/api/embed") {
                                json!({"embeddings":[vector]})
                            } else {
                                json!({"data":[{"embedding":vector}]})
                            };
                        }
                        201 => {
                            res["choices"][0]["message"]["tool_calls"] =
                                json!([{"function":{"name":"must_never_run"}}])
                        }
                        202 => {
                            res["choices"][0]["message"]["content"] =
                                json!("session-fixture-secret")
                        }
                        203 => res["choices"][0]["message"]["content"] = json!("   "),
                        204 => res["choices"][0]["finish_reason"] = json!("length"),
                        300.. => res = json!({"error":"session-fixture-secret"}),
                        _ => (),
                    }
                    let text = if status == 205 {
                        "invalid".into()
                    } else {
                        res.to_string()
                    };
                    state.active.fetch_sub(1, Ordering::SeqCst);
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} mock\r\nConnection: close\r\nLocation: /must-not-follow\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{text}",
                        text.len()
                    );
                });
            }
        });
        Self {
            url,
            stats,
            worker: Some(worker),
        }
    }
    pub fn count(&self) -> usize {
        self.stats.calls.lock().unwrap().len()
    }
    pub fn peak(&self) -> usize {
        self.stats.peak.load(Ordering::SeqCst)
    }
}
impl Drop for Mock {
    fn drop(&mut self) {
        drop(TcpStream::connect(self.url.trim_start_matches("http://")).unwrap());
        self.worker.take().unwrap().join().unwrap()
    }
}
