use anyhow::{Context, Result, anyhow};
use rquickjs::{CatchResultExt, Context as JsContext, Function, Runtime};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const EJS_BUNDLE_JS: &str = include_str!("../../../assets/js/ejs_bundle.js");

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum EjsInput<'a> {
    #[serde(rename = "player")]
    Player {
        player: &'a str,
        requests: Vec<EjsChallengeRequest<'a>>,
        output_preprocessed: bool,
    },
    #[serde(rename = "preprocessed")]
    Preprocessed {
        preprocessed_player: &'a str,
        requests: Vec<EjsChallengeRequest<'a>>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct EjsChallengeRequest<'a> {
    #[serde(rename = "type")]
    pub kind: &'a str, // "n" or "sig"
    pub challenges: Vec<&'a str>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EjsOutput {
    #[serde(rename = "type")]
    pub kind: String,
    pub responses: Vec<EjsChallengeResponse>,
    pub preprocessed_player: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum EjsChallengeResponse {
    #[serde(rename = "result")]
    Result { data: HashMap<String, String> },
    #[serde(rename = "error")]
    Error { error: String },
}

pub struct JsChallengeSolver {
    _runtime: Runtime,
    context: JsContext,
}

impl JsChallengeSolver {
    pub fn new() -> Result<Self> {
        let runtime = Runtime::new().context("create QuickJS runtime")?;
        runtime.set_memory_limit(512 * 1024 * 1024);
        runtime.set_max_stack_size(32 * 1024 * 1024);
        let context = JsContext::full(&runtime).context("create QuickJS context")?;
        context.with(|ctx| -> Result<()> {
            ctx.eval::<(), _>(EJS_BUNDLE_JS)
                .catch(&ctx)
                .map_err(|e| anyhow!("eval ejs_bundle.js: {e}"))?;
            Ok(())
        })?;
        Ok(Self {
            _runtime: runtime,
            context,
        })
    }

    pub fn solve_player(
        &self,
        player_js: &str,
        n_challenges: &[&str],
        sig_challenges: &[&str],
    ) -> Result<EjsOutput> {
        let mut requests = Vec::new();
        if !n_challenges.is_empty() {
            requests.push(EjsChallengeRequest {
                kind: "n",
                challenges: n_challenges.to_vec(),
            });
        }
        if !sig_challenges.is_empty() {
            requests.push(EjsChallengeRequest {
                kind: "sig",
                challenges: sig_challenges.to_vec(),
            });
        }
        let input = EjsInput::Player {
            player: player_js,
            requests,
            output_preprocessed: true,
        };
        self.call_jsc(&input)
    }

    pub fn solve_preprocessed(
        &self,
        preprocessed_player: &str,
        n_challenges: &[&str],
        sig_challenges: &[&str],
    ) -> Result<EjsOutput> {
        let mut requests = Vec::new();
        if !n_challenges.is_empty() {
            requests.push(EjsChallengeRequest {
                kind: "n",
                challenges: n_challenges.to_vec(),
            });
        }
        if !sig_challenges.is_empty() {
            requests.push(EjsChallengeRequest {
                kind: "sig",
                challenges: sig_challenges.to_vec(),
            });
        }
        let input = EjsInput::Preprocessed {
            preprocessed_player,
            requests,
        };
        self.call_jsc(&input)
    }

    fn call_jsc(&self, input: &EjsInput<'_>) -> Result<EjsOutput> {
        let payload = serde_json::to_string(input)?;
        let out_json: String = self.context.with(|ctx| -> Result<String> {
            let globals = ctx.globals();
            let jsc_fn: Function = globals
                .get("jsc")
                .map_err(|e| anyhow!("missing global jsc fn: {e:?}"))?;
            let json_obj: rquickjs::Object = globals
                .get("JSON")
                .map_err(|e| anyhow!("missing JSON global: {e:?}"))?;
            let parse_fn: Function = json_obj
                .get("parse")
                .map_err(|e| anyhow!("missing JSON.parse: {e:?}"))?;
            let stringify_fn: Function = json_obj
                .get("stringify")
                .map_err(|e| anyhow!("missing JSON.stringify: {e:?}"))?;
            let arg: rquickjs::Value = parse_fn
                .call((payload,))
                .map_err(|e| anyhow!("JSON.parse input failed: {e:?}"))?;
            let res: rquickjs::Value = jsc_fn
                .call((arg,))
                .catch(&ctx)
                .map_err(|e| anyhow!("jsc() call failed: {e}"))?;
            let out: String = stringify_fn
                .call((res,))
                .map_err(|e| anyhow!("JSON.stringify output failed: {e:?}"))?;
            Ok(out)
        })?;
        self._runtime.run_gc();
        let parsed: EjsOutput = serde_json::from_str(&out_json)?;
        Ok(parsed)
    }

    pub fn load_cached_preprocessed(cache_dir: &Path, player_id: &str) -> Option<String> {
        let p = cache_dir.join(format!("player_{player_id}.preprocessed.js"));
        std::fs::read_to_string(p).ok()
    }

    pub fn save_cached_preprocessed(
        cache_dir: &Path,
        player_id: &str,
        preprocessed: &str,
    ) -> Result<()> {
        std::fs::create_dir_all(cache_dir)?;
        let p = cache_dir.join(format!("player_{player_id}.preprocessed.js"));
        std::fs::write(p, preprocessed)?;
        Ok(())
    }
}
