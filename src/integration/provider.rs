use std::sync::Arc;
use std::time::Duration;

use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::cache::MemoryCache;
use crate::checker::VatChecker;
use crate::hmrc::HmrcClient;
use crate::integration::config::VatConfig;
use crate::vies::ViesClient;

/// Registers the `vat` config section, the [`VatChecker`] singleton and the `vat:check` command.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_vat::VatServiceProvider);
/// })
/// ```
///
/// Resolve the checker anywhere with `laravel::resolve::<VatChecker>().await?` or
/// `Inject<VatChecker>`. Answers are cached in memory for `VAT_CACHE_TTL` seconds; to share the
/// cache between instances, build the checker yourself with your own [`crate::VatCache`].
#[derive(Debug, Clone, Copy, Default)]
pub struct VatServiceProvider;

impl ServiceProvider for VatServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| {
            let settings = app.config().section::<VatConfig>().clone();
            let mut checker = VatChecker::new(ViesClient::new(settings.vies_settings()?)?);

            if let Some(hmrc) = settings.hmrc_settings()? {
                checker = checker.with_hmrc(HmrcClient::new(hmrc)?);
            }

            let ttl = Duration::from(settings.cache_ttl);

            if !ttl.is_zero() {
                checker = checker.with_cache(Arc::new(MemoryCache::new()), ttl);
            }

            Ok(checker)
        });

        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
