use axum::body::Body;
use axum::http::{HeaderValue, header};
use axum::response::Response;

const SVG: &[u8] = include_bytes!("../../../assets/favicon.svg");
const APPLE_TOUCH: &[u8] = include_bytes!("../../../assets/apple-touch-icon.png");

/// Favicons are immutable build artifacts, so let browsers keep them for a
/// week instead of re-fetching them on every navigation.
const CACHE_CONTROL: &str = "public, max-age=604800";

pub async fn svg() -> Response {
    asset(SVG, "image/svg+xml")
}

pub async fn apple_touch() -> Response {
    asset(APPLE_TOUCH, "image/png")
}

fn asset(bytes: &'static [u8], content_type: &'static str) -> Response {
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(CACHE_CONTROL),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header;

    async fn body_bytes(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec()
    }

    #[tokio::test]
    async fn every_asset_is_non_empty_and_has_a_content_type() {
        let cases = [
            (svg().await, "image/svg+xml"),
            (apple_touch().await, "image/png"),
        ];

        for (response, expected_type) in cases {
            assert_eq!(
                response
                    .headers()
                    .get(header::CONTENT_TYPE)
                    .unwrap()
                    .to_str()
                    .unwrap(),
                expected_type
            );
            assert_eq!(
                response
                    .headers()
                    .get(header::CACHE_CONTROL)
                    .unwrap()
                    .to_str()
                    .unwrap(),
                CACHE_CONTROL
            );
            assert!(!body_bytes(response).await.is_empty());
        }
    }
}
