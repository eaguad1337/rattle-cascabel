//! A small path router for Cascabel, in the style of Express.
//!
//! A pattern is a path whose segments are fixed text, a named parameter
//! (`:id`) or a final wildcard (`*` or `*rest`) that takes the rest of the
//! path. Routes are tried in the order that they were added, and the first
//! match wins. The router knows nothing of HTTP beyond a method's name, so it
//! can hold any kind of value.

/// One segment of a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Segment {
    Fixed(String),
    Parameter(String),
    Wildcard(String),
}

/// A parsed route pattern, such as `/users/:id`.
#[derive(Clone, Debug)]
pub struct Pattern {
    segments: Vec<Segment>,
}

/// Why a pattern was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternError {
    MissingSlash,
    EmptyParameterName,
    WildcardNotLast,
}

impl PatternError {
    pub fn message(&self) -> &'static str {
        match self {
            PatternError::MissingSlash => "a route pattern must start with a slash",
            PatternError::EmptyParameterName => "a route parameter needs a name, as in `:id`",
            PatternError::WildcardNotLast => "a wildcard must be the last segment",
        }
    }
}

/// The parts of a path between slashes. Empty parts are skipped, so
/// `/a//b/` has the same segments as `/a/b`.
fn split_path(path: &str) -> Vec<&str> {
    let bytes = path.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i <= bytes.len() {
        if i == bytes.len() || bytes[i] == b'/' {
            if i > start {
                parts.push(&path[start..i]);
            }
            start = i + 1;
        }
        i += 1;
    }
    parts
}

/// Where the rest of the path starts after skipping `count` segments.
fn offset_after(path: &str, count: usize) -> usize {
    let bytes = path.as_bytes();
    let mut seen = 0;
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] == b'/' {
            i += 1;
        }
        if seen == count {
            return i;
        }
        while i < bytes.len() && bytes[i] != b'/' {
            i += 1;
        }
        seen += 1;
    }
    bytes.len()
}

impl Pattern {
    pub fn parse(pattern: &str) -> Result<Pattern, PatternError> {
        let bytes = pattern.as_bytes();
        if bytes.is_empty() || bytes[0] != b'/' {
            return Err(PatternError::MissingSlash);
        }
        let parts = split_path(pattern);
        let mut segments = Vec::new();
        let mut i = 0;
        while i < parts.len() {
            let part = parts[i];
            let first = part.as_bytes()[0];
            if first == b':' {
                if part.len() == 1 {
                    return Err(PatternError::EmptyParameterName);
                }
                segments.push(Segment::Parameter(String::from(&part[1..])));
            } else if first == b'*' {
                if i + 1 != parts.len() {
                    return Err(PatternError::WildcardNotLast);
                }
                let name = if part.len() == 1 { "*" } else { &part[1..] };
                segments.push(Segment::Wildcard(String::from(name)));
            } else {
                segments.push(Segment::Fixed(String::from(part)));
            }
            i += 1;
        }
        Ok(Pattern { segments })
    }

    /// The parameters that `path` gives this pattern, if it matches.
    pub fn matches(&self, path: &str) -> Option<Vec<(String, String)>> {
        let parts = split_path(path);
        let mut params = Vec::new();
        let mut i = 0;
        while i < self.segments.len() {
            match &self.segments[i] {
                Segment::Wildcard(name) => {
                    let rest = &path[offset_after(path, i)..];
                    params.push((name.clone(), String::from(rest)));
                    return Some(params);
                }
                Segment::Parameter(name) => {
                    if i >= parts.len() {
                        return None;
                    }
                    params.push((name.clone(), String::from(parts[i])));
                }
                Segment::Fixed(text) => {
                    if i >= parts.len() || parts[i] != text.as_str() {
                        return None;
                    }
                }
            }
            i += 1;
        }
        if parts.len() == self.segments.len() {
            Some(params)
        } else {
            None
        }
    }
}

struct Route<T> {
    /// `None` answers every method.
    method: Option<String>,
    pattern: Pattern,
    value: T,
}

/// What a lookup found.
pub enum Lookup<'a, T> {
    Found { value: &'a T, params: Vec<(String, String)> },
    /// The path exists under other methods, which are listed for `Allow`.
    MethodNotAllowed { allowed: Vec<String> },
    NotFound,
}

/// An ordered table of routes.
pub struct Router<T> {
    routes: Vec<Route<T>>,
}

impl<T> Router<T> {
    pub fn new() -> Router<T> {
        Router { routes: Vec::new() }
    }

    /// Adds a route for one method, such as `"GET"`.
    pub fn add(&mut self, method: &str, pattern: &str, value: T) -> Result<(), PatternError> {
        let pattern = Pattern::parse(pattern)?;
        self.routes.push(Route { method: Some(String::from(method)), pattern, value });
        Ok(())
    }

    /// Adds a route that answers every method.
    pub fn add_any(&mut self, pattern: &str, value: T) -> Result<(), PatternError> {
        let pattern = Pattern::parse(pattern)?;
        self.routes.push(Route { method: None, pattern, value });
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub fn lookup(&self, method: &str, path: &str) -> Lookup<'_, T> {
        let mut allowed: Vec<String> = Vec::new();
        let mut i = 0;
        while i < self.routes.len() {
            let route = &self.routes[i];
            match route.pattern.matches(path) {
                Some(params) => match &route.method {
                    None => return Lookup::Found { value: &route.value, params },
                    Some(name) => {
                        if name.as_str() == method {
                            return Lookup::Found { value: &route.value, params };
                        }
                        let mut is_listed = false;
                        let mut j = 0;
                        while j < allowed.len() {
                            if allowed[j].as_str() == name.as_str() {
                                is_listed = true;
                            }
                            j += 1;
                        }
                        if !is_listed {
                            allowed.push(name.clone());
                        }
                    }
                },
                None => {}
            }
            i += 1;
        }
        if allowed.is_empty() {
            Lookup::NotFound
        } else {
            Lookup::MethodNotAllowed { allowed }
        }
    }
}

impl<T> Default for Router<T> {
    fn default() -> Router<T> {
        Router::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params_of(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
        Pattern::parse(pattern).unwrap().matches(path)
    }

    fn pair(name: &str, value: &str) -> (String, String) {
        (String::from(name), String::from(value))
    }

    #[test]
    fn matches_fixed_paths() {
        assert_eq!(params_of("/", "/"), Some(Vec::new()));
        assert_eq!(params_of("/about", "/about"), Some(Vec::new()));
        assert_eq!(params_of("/about", "/about/"), Some(Vec::new()));
        assert_eq!(params_of("/about", "/About"), None);
        assert_eq!(params_of("/about", "/about/us"), None);
        assert_eq!(params_of("/a/b", "/a"), None);
        assert_eq!(params_of("/", "/x"), None);
    }

    #[test]
    fn captures_parameters() {
        assert_eq!(params_of("/users/:id", "/users/42"), Some(vec![pair("id", "42")]));
        assert_eq!(
            params_of("/users/:id/posts/:post", "/users/7/posts/abc"),
            Some(vec![pair("id", "7"), pair("post", "abc")])
        );
        assert_eq!(params_of("/users/:id", "/users"), None);
        assert_eq!(params_of("/users/:id", "/users/1/2"), None);
    }

    #[test]
    fn captures_the_rest() {
        assert_eq!(params_of("/files/*path", "/files/a/b.txt"), Some(vec![pair("path", "a/b.txt")]));
        assert_eq!(params_of("/files/*", "/files"), Some(vec![pair("*", "")]));
        assert_eq!(params_of("/*", "/anything/at/all"), Some(vec![pair("*", "anything/at/all")]));
        assert_eq!(params_of("/files/*path", "/other/a"), None);
    }

    #[test]
    fn refuses_bad_patterns() {
        assert_eq!(Pattern::parse("users").unwrap_err(), PatternError::MissingSlash);
        assert_eq!(Pattern::parse("").unwrap_err(), PatternError::MissingSlash);
        assert_eq!(Pattern::parse("/a/:").unwrap_err(), PatternError::EmptyParameterName);
        assert_eq!(Pattern::parse("/*rest/more").unwrap_err(), PatternError::WildcardNotLast);
    }

    #[test]
    fn looks_up_by_method_in_order() {
        let mut router = Router::new();
        router.add("GET", "/users/new", 1).unwrap();
        router.add("GET", "/users/:id", 2).unwrap();
        router.add("POST", "/users", 3).unwrap();
        router.add("DELETE", "/users/:id", 4).unwrap();
        router.add_any("/health", 5).unwrap();

        match router.lookup("GET", "/users/new") {
            Lookup::Found { value, params } => {
                assert_eq!(*value, 1);
                assert!(params.is_empty());
            }
            _ => panic!("expected the fixed route"),
        }
        match router.lookup("GET", "/users/9") {
            Lookup::Found { value, params } => {
                assert_eq!(*value, 2);
                assert_eq!(params, vec![pair("id", "9")]);
            }
            _ => panic!("expected the parameter route"),
        }
        match router.lookup("PATCH", "/health") {
            Lookup::Found { value, .. } => assert_eq!(*value, 5),
            _ => panic!("expected the any-method route"),
        }
        match router.lookup("PUT", "/users/9") {
            Lookup::MethodNotAllowed { allowed } => {
                assert_eq!(allowed, vec![String::from("GET"), String::from("DELETE")]);
            }
            _ => panic!("expected 405"),
        }
        match router.lookup("GET", "/nothing") {
            Lookup::NotFound => {}
            _ => panic!("expected 404"),
        }
    }
}
