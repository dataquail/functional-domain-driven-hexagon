/// The absolute callback URL the code exchange presents: the configured redirect URI for origin
/// and path, and only the query string from the inbound request. The `/api/*` proxy strips the
/// prefix the issuer registered, so the inbound path never matches it.
pub fn build_callback_url(env_redirect_uri: &str, request_uri: &str) -> String {
    match request_uri.find('?') {
        Some(query_index) => format!("{env_redirect_uri}{}", &request_uri[query_index..]),
        None => env_redirect_uri.to_owned(),
    }
}
