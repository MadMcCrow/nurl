use std::io::Write;
use eyre::{Result, bail};
use serde_json::json;
use crate::{Url, config::FetcherConfig, fetcher::Fetcher};

pub struct BuiltinsFetchClosure;

const NO_PATH: &str = "builtins.fetchClosure requires a store path as revision";

impl<'a> Fetcher<'a> for BuiltinsFetchClosure {
    fn fetch_nix(&self, out: &mut impl Write, url: &'a Url, mut cfg: FetcherConfig) -> Result<()> {
        let Some(path) = cfg.rev.clone() else {
            bail!(NO_PATH);
        };
        let indent = " ".repeat(cfg.indent);

        writeln!(out, "builtins.fetchClosure {{")?;

        if let Some(store) = cfg.overwrites.remove("fromStore") {
            writeln!(out, "{indent}  fromStore = {store};")?;
        } else {
            writeln!(out, r#"{indent}  fromStore = "{url}";"#)?;
        }

        if let Some(rev) = &cfg.overwrite_rev {
            writeln!(out, "{indent}  fromPath = {rev};")?;
        } else if let Some(overwrite) = cfg.overwrites.remove("fromPath") {
            writeln!(out, "{indent}  fromPath = {overwrite};")?;
        } else {
            writeln!(out, r#"{indent}  fromPath = "{path}";"#)?;
        }

        if let Some(value) = cfg.overwrites.remove("inputAddressed") {
            writeln!(out, "{indent}  inputAddressed = {value};")?;
        } else {
            writeln!(out, "{indent}  inputAddressed = true;")?;
        }

        cfg.write_nix_args(out, &indent)?;
        write!(out, "{indent}}}")?;

        Ok(())
    }

    fn fetch_hash(&self, _: &mut impl Write, _: &'a Url, _: FetcherConfig) -> Result<()> {
        bail!("builtins.fetchClosure does not support hashes");
    }

    fn fetch_json(&self, out: &mut impl Write, url: &'a Url, cfg: FetcherConfig) -> Result<()> {
        let Some(path) = cfg.rev.clone() else {
            bail!(NO_PATH);
        };

        let mut args = json!({
            "fromStore": url.as_str(),
            "fromPath": path,
            "inputAddressed": true,
        });
        cfg.extend_fetcher_args(&mut args, "fromPath");

        serde_json::to_writer(
            out,
            &json!({
                "fetcher": "builtins.fetchClosure",
                "args": args,
            }),
        )?;

        Ok(())
    }

    fn to_json(&'a self, out: &mut impl Write, url: &'a Url, rev: Option<String>) -> Result<()> {
        let mut args = json!({ "fromStore": url.as_str() });
        if let Some(path) = rev {
            args["fromPath"] = json!(path);
        }

        serde_json::to_writer(
            out,
            &json!({
                "fetcher": "builtins.fetchClosure",
                "args": args,
            }),
        )?;

        Ok(())
    }
}
