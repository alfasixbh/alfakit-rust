use laravel::config::Section;

/// The public demo (`DEMO.md`): one shared sign-in, rebuilt every hour by `demo:reset`.
#[derive(Debug, Clone, Section)]
pub struct Demo {
    /// Serve the panels as the public demo: the demo sign-in on the login page, no
    /// registration, password reset or profile page, rate limits on writes and uploads, and the
    /// maintenance page while `demo:reset` runs.
    #[env("DEMO_MODE", default = false)]
    pub enabled: bool,

    /// The reverse proxies whose `X-Forwarded-*` headers are trusted (`127.0.0.1,::1` for an
    /// Nginx on the same machine). Empty: none.
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted_proxies: Vec<String>,
}
