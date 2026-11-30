use eyre::Result;
use crate::{Url, config::FetcherConfig, prefetch::flake_prefetch, revless::RevlessFetcher};
pub struct BuiltinsFetchTarball;

impl RevlessFetcher for BuiltinsFetchTarball {
    const NAME: &'static str = "builtins.fetchTarball";
    const HASH_KEY: &'static str = "sha256";
    fn fetch(&self, url: &Url, _: &FetcherConfig) -> Result<String> {
        flake_prefetch(format!("tarball+{url}"))
    }
}
