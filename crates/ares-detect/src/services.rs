//! Tokens of services that need no kind of their own: what to do about them is the same.

use crate::finding::{Candidate, Kind};
use crate::heuristics::is_fake_token;
use crate::pattern::Pattern;

static STARTS: Pattern = Pattern::new(concat!(
    r"(?-u:\b)(?:",
    // Hugging Face, Groq, xAI, Perplexity, Replicate, OpenRouter, DeepSeek
    r"hf_[A-Za-z0-9]{30,}|gsk_[A-Za-z0-9]{40,}|xai-[A-Za-z0-9]{60,}|pplx-[A-Za-z0-9]{40,}",
    r"|r8_[A-Za-z0-9]{37}|sk-or-v1-[a-f0-9]{64}|sk-[a-f0-9]{32}",
    // SendGrid, DigitalOcean, Vault, Docker, PyPI, Shopify, Stripe webhooks
    r"|SG\.[A-Za-z0-9_-]{16,32}\.[A-Za-z0-9_-]{32,64}|do[opr]_v1_[a-f0-9]{64}",
    r"|hv[sb]\.[A-Za-z0-9_-]{24,}|dckr_[op]at_[A-Za-z0-9_-]{20,}|pypi-AgE[A-Za-z0-9_-]{50,}",
    r"|shp(?:at|ca|pa|ss)_[A-Fa-f0-9]{32}|whsec_[A-Za-z0-9+/=]{24,}",
    // Linear, Supabase, Databricks, Figma, Notion, Postman, New Relic, Grafana, Doppler, Sentry
    r"|lin_api_[A-Za-z0-9]{32,}|sbp_[a-f0-9]{40}|sb_secret_[A-Za-z0-9_-]{20,}",
    r"|dapi[a-f0-9]{32}|figd_[A-Za-z0-9_-]{36,}|ntn_[A-Za-z0-9]{40,}",
    r"|PMAK-[a-f0-9]{24}-[a-f0-9]{34}|NRAK-[A-Z0-9]{27}|glsa_[A-Za-z0-9]{32}_[a-f0-9]{8}",
    r"|dp\.(?:pt|st|ct|sa|scim|audit)\.[A-Za-z0-9._-]{40,}|sntry[su]_[A-Za-z0-9+/=_-]{40,}",
    // Google sign-in, other GitLab tokens, age
    r"|GOCSPX-[A-Za-z0-9_-]{20,}|1//0[A-Za-z0-9_-]{40,}|ya29\.[A-Za-z0-9_-]{40,}",
    r"|gl(?:dt|rt|ptt|ft|cbt|soat)-[A-Za-z0-9_-]{20,}|AGE-SECRET-KEY-1[0-9A-Z]{58}",
    r")",
));
static TELEGRAM: Pattern =
    Pattern::new(r"(?-u:\b)[0-9]{8,10}:AA[A-Za-z0-9_-]{33}(?:[^A-Za-z0-9_-]|$)");
const TELEGRAM_KEY: usize = 35;

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for found in STARTS.matches(text) {
        // Long names in code start like this too, but have no digits.
        let has_digit = found.as_str()[4..].contains(|c: char| c.is_ascii_digit());
        if has_digit && !is_fake_token(found.as_str()) {
            out.push(Candidate::new(Kind::ServiceToken, found.range()));
        }
    }
    for found in TELEGRAM.matches(text) {
        let colon = found.as_str().find(':').unwrap_or_default();
        let span = found.start()..found.start() + colon + 1 + TELEGRAM_KEY;
        if !is_fake_token(&text[span.clone()]) {
            out.push(Candidate::new(Kind::ServiceToken, span));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(STARTS.get().is_some());
        assert!(TELEGRAM.get().is_some());
    }
}
