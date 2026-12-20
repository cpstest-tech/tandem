use super::{Provider, process};
use std::sync::{atomic::AtomicBool, mpsc};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderHealth {
    Ready { version: Option<String> },
    KeyConfigured,
    KeyMissing,
    Unavailable { reason: String },
}

pub struct Probe {
    rx: mpsc::Receiver<Vec<(Provider, ProviderHealth)>>,
}

impl Probe {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut statuses = Vec::new();
            for provider in Provider::ALL {
                let status = if let Some(executable) = provider.executable() {
                    match process::run(
                        process::program(executable).arg("--version"),
                        &AtomicBool::new(false),
                        Duration::from_secs(5),
                    ) {
                        Ok(version) => {
                            let trimmed = version.trim().chars().take(150).collect::<String>();
                            ProviderHealth::Ready {
                                version: (!trimmed.is_empty()).then_some(trimmed),
                            }
                        }
                        Err(error) => ProviderHealth::Unavailable {
                            reason: error.chars().take(300).collect::<String>(),
                        },
                    }
                } else if crate::gemini::load_key().is_ok_and(|key| !key.is_empty())
                    || std::env::var("GEMINI_API_KEY").is_ok_and(|key| !key.trim().is_empty())
                {
                    ProviderHealth::KeyConfigured
                } else {
                    ProviderHealth::KeyMissing
                };
                statuses.push((provider, status));
            }
            let _ = tx.send(statuses);
        });
        Self { rx }
    }

    pub fn poll(&self) -> Option<Vec<(Provider, ProviderHealth)>> {
        self.rx.try_recv().ok()
    }
}
