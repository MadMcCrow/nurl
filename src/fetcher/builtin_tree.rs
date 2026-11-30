use std::io::Write;
use eyre::{Result, bail};
use serde_json::{Value, json};

use crate::{
    Url,
    config::FetcherConfig,
    fetcher::Fetcher,
    prefetch::{flake_prefetch, git_prefetch},
};

#[derive(Clone, Copy)]
pub enum TreeType {
    GitHub,
    Git,
    Tarball,
}

pub struct BuiltinsFetchTree(pub TreeType);

fn rev_key(rev: &str) -> &'static str {
    if rev.len() == 40 { "rev" } else { "ref" }
}

fn github_values(url: &Url) -> Result<[String; 2]> {
    let mut xs = url.path_segments();
    match (xs.next(), xs.next()) {
        (Some(owner), Some(repo)) if !owner.is_empty() && !repo.is_empty() => Ok([
            owner.to_owned(),
            repo.strip_suffix(".git").unwrap_or(repo).to_owned(),
        ]),
        _ => bail!("failed to parse {url}"),
    }
}

impl BuiltinsFetchTree {
    /// attributes, without the hash
    fn attrs(&self, url: &Url, rev: Option<&str>) -> Result<Vec<(&'static str, String)>> {
        Ok(match (self.0, rev) {
            (TreeType::Tarball, None) => {
                vec![("type", "tarball".into()), ("url", url.to_string())]
            }
            (TreeType::Tarball, Some(_)) => {
                bail!("builtins.fetchTree with a tarball does not support revisions")
            }
            (_, None) => {
                bail!("builtins.fetchTree does not support fetching the latest revision")
            }
            (TreeType::GitHub, Some(rev)) => {
                let [owner, repo] = github_values(url)?;
                let rev = rev.strip_prefix("refs/tags/").unwrap_or(rev);
                vec![
                    ("type", "github".into()),
                    ("owner", owner),
                    ("repo", repo),
                    (rev_key(rev), rev.to_owned()),
                ]
            }
            (TreeType::Git, Some(rev)) => vec![
                ("type", "git".into()),
                ("url", url.to_string()),
                (rev_key(rev), rev.to_owned()),
            ],
        })
    }

    fn hash(&self, url: &Url, rev: Option<&str>) -> Result<String> {
        match (self.0, rev) {
            (TreeType::Tarball, _) => flake_prefetch(format!("tarball+{url}")),
            (TreeType::GitHub, Some(rev)) => {
                let [owner, repo] = github_values(url)?;
                let rev = rev.strip_prefix("refs/tags/").unwrap_or(rev);
                flake_prefetch(format!("github:{owner}/{repo}/{rev}"))
            }
            (TreeType::Git, Some(rev)) => {
                git_prefetch(url.as_str().starts_with("git://"), url.as_str(), rev, false)
            }
            (_, None) => {
                bail!("builtins.fetchTree does not support fetching the latest revision")
            }
        }
    }

    fn resolve(
        &self,
        url: &Url,
        cfg: &FetcherConfig,
    ) -> Result<(Vec<(&'static str, String)>, String)> {
        if cfg.submodules.is_some() {
            bail!("builtins.fetchTree does not support --submodules");
        }
        let rev = cfg.rev.as_deref();
        let attrs = self.attrs(url, rev)?;
        let hash = self.hash(url, rev)?;
        Ok((attrs, hash))
    }
}

impl<'a> Fetcher<'a> for BuiltinsFetchTree {
    fn fetch_nix(&self, out: &mut impl Write, url: &'a Url, mut cfg: FetcherConfig) -> Result<()> {
        let (attrs, hash) = self.resolve(url, &cfg)?;
        let indent = " ".repeat(cfg.indent);

        writeln!(out, "builtins.fetchTree {{")?;
        for (key, value) in attrs.into_iter().chain([("narHash", hash)]) {
            if matches!(key, "rev" | "ref")
                && let Some(rev) = &cfg.overwrite_rev
            {
                writeln!(out, "{indent}  {key} = {rev};")?;
            } else if let Some(overwrite) = cfg.overwrites.remove(key) {
                writeln!(out, "{indent}  {key} = {overwrite};")?;
            } else {
                writeln!(out, r#"{indent}  {key} = "{value}";"#)?;
            }
        }

        cfg.write_nix_args(out, &indent)?;
        write!(out, "{indent}}}")?;

        Ok(())
    }

    fn fetch_hash(&self, out: &mut impl Write, url: &'a Url, cfg: FetcherConfig) -> Result<()> {
        let (_, hash) = self.resolve(url, &cfg)?;
        write!(out, "{hash}")?;
        Ok(())
    }

    fn fetch_json(&self, out: &mut impl Write, url: &'a Url, cfg: FetcherConfig) -> Result<()> {
        let key = cfg.rev.as_deref().map_or("rev", rev_key);
        let (attrs, hash) = self.resolve(url, &cfg)?;

        let mut args = Value::from_iter(attrs.into_iter().chain([("narHash", hash)]));
        cfg.extend_fetcher_args(&mut args, key);

        serde_json::to_writer(
            out,
            &json!({
                "fetcher": "builtins.fetchTree",
                "args": args,
            }),
        )?;

        Ok(())
    }

    fn to_json(&'a self, out: &mut impl Write, url: &'a Url, rev: Option<String>) -> Result<()> {
        let attrs = self.attrs(url, rev.as_deref())?;
        serde_json::to_writer(
            out,
            &json!({
                "fetcher": "builtins.fetchTree",
                "args": Value::from_iter(attrs),
            }),
        )?;
        Ok(())
    }
}
