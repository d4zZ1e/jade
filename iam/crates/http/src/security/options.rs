use std::time::Duration;

#[derive(Clone)]
pub struct HttpOptions {
    pub timeout: Duration,
    pub body_limit: usize,
    pub ip_rate: u32,
    pub subject_rate: u32,
    pub rate_capacity: usize,
    pub cors_origins: Vec<String>,
    pub trusted_proxies: Vec<ipnet::IpNet>,
    pub https: bool,
}
impl Default for HttpOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            body_limit: 2 * 1024 * 1024,
            ip_rate: 100,
            subject_rate: 100,
            rate_capacity: 10000,
            cors_origins: vec![],
            trusted_proxies: vec![],
            https: false,
        }
    }
}
