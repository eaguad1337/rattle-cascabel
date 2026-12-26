use cascabel_http::{Request, Response};
use cascabel_json::{parse, JsonError, Value};

/// Adds `request.json()`, in the role of Express's `express.json()`.
pub trait JsonRequest {
    /// The body, parsed as JSON.
    fn json(&self) -> Result<Value, JsonError>;
}

impl JsonRequest for Request {
    fn json(&self) -> Result<Value, JsonError> {
        match self.text() {
            Some(text) => parse(text),
            None => Err(JsonError { position: 0, message: "the body is not UTF-8" }),
        }
    }
}

/// Adds `response.json(&value)`.
pub trait JsonResponse {
    /// Sends a JSON value with the `application/json` content type.
    fn json(&mut self, value: &Value) -> &mut Response;
}

impl JsonResponse for Response {
    fn json(&mut self, value: &Value) -> &mut Response {
        self.json_text(value.to_json().as_str())
    }
}
