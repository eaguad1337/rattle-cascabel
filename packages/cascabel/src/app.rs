use std::io;
use std::sync::Arc;

use cascabel_http::{Method, Request, Response};
use cascabel_router::{Lookup, Router};
use cascabel_server::{Server, ServerConfig};

/// A route's function. It reads the request and fills in the response.
pub type Handler = Box<dyn Fn(&Request, &mut Response) + Send + Sync>;

/// A function that runs around the rest of the chain. It calls `next.run` to go
/// on, or returns without calling it to answer by itself.
pub type Middleware = Box<dyn Fn(&mut Request, &mut Response, Next) + Send + Sync>;

/// The rest of the chain: the middleware that is left, and then the route.
pub struct Next<'a> {
    app: &'a App,
    index: usize,
}

impl<'a> Next<'a> {
    /// Runs the rest of the chain. When it returns, the response is filled in,
    /// and the caller may still change it.
    pub fn run(self, request: &mut Request, response: &mut Response) {
        if self.index < self.app.middleware.len() {
            let next = Next { app: self.app, index: self.index + 1 };
            (self.app.middleware[self.index])(request, response, next);
        } else {
            self.app.dispatch(request, response);
        }
    }
}

/// An application: routes, middleware and the server's settings.
pub struct App {
    router: Router<Handler>,
    middleware: Vec<Middleware>,
    config: ServerConfig,
}

impl App {
    pub fn new() -> App {
        App { router: Router::new(), middleware: Vec::new(), config: ServerConfig::new() }
    }

    /// Replaces the server's limits and timeouts.
    pub fn configure(&mut self, config: ServerConfig) -> &mut App {
        self.config = config;
        self
    }

    /// Adds middleware, which runs for every request in the order added. This is
    /// Express's `app.use`, renamed since `use` is a keyword.
    pub fn middleware<M>(&mut self, middleware: M) -> &mut App
    where
        M: Fn(&mut Request, &mut Response, Next) + Send + Sync + 'static,
    {
        self.middleware.push(Box::new(middleware));
        self
    }

    /// Adds a route for one method.
    ///
    /// # Panics
    ///
    /// If the pattern is malformed. Routes are set up at startup, so a bad one
    /// should stop the program there and not at the first request.
    pub fn route<H>(&mut self, method: Method, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        match self.router.add(method.as_str(), pattern, Box::new(handler)) {
            Ok(()) => {}
            Err(error) => panic!("invalid route {}: {}", pattern, error.message()),
        }
        self
    }

    pub fn get<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        self.route(Method::Get, pattern, handler)
    }

    pub fn post<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        self.route(Method::Post, pattern, handler)
    }

    pub fn put<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        self.route(Method::Put, pattern, handler)
    }

    pub fn patch<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        self.route(Method::Patch, pattern, handler)
    }

    pub fn delete<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        self.route(Method::Delete, pattern, handler)
    }

    pub fn options<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        self.route(Method::Options, pattern, handler)
    }

    /// Adds a route that answers every method.
    pub fn all<H>(&mut self, pattern: &str, handler: H) -> &mut App
    where
        H: Fn(&Request, &mut Response) + Send + Sync + 'static,
    {
        match self.router.add_any(pattern, Box::new(handler)) {
            Ok(()) => {}
            Err(error) => panic!("invalid route {}: {}", pattern, error.message()),
        }
        self
    }

    /// Finds the route and runs it. A `HEAD` falls back to the `GET` route.
    fn dispatch(&self, request: &mut Request, response: &mut Response) {
        let mut found = self.router.lookup(request.method.as_str(), request.path.as_str());
        if request.method == Method::Head {
            let is_found = match &found {
                Lookup::Found { .. } => true,
                _ => false,
            };
            if !is_found {
                found = self.router.lookup("GET", request.path.as_str());
            }
        }
        match found {
            Lookup::Found { value, params } => {
                request.params = params;
                value(request, response);
            }
            Lookup::MethodNotAllowed { allowed } => {
                let mut list = String::new();
                let mut i = 0;
                while i < allowed.len() {
                    if i > 0 {
                        list.push_str(", ");
                    }
                    list.push_str(allowed[i].as_str());
                    i += 1;
                }
                response.status(405).set("Allow", list.as_str()).send("Method Not Allowed");
            }
            Lookup::NotFound => {
                response.status(404).send("Not Found");
            }
        }
    }

    /// Answers one request with no socket, which is how to test an app.
    pub fn handle(&self, mut request: Request) -> Response {
        let mut response = Response::new();
        let next = Next { app: self, index: 0 };
        next.run(&mut request, &mut response);
        response
    }

    /// Serves on a socket that is already bound.
    pub fn serve(self, server: Server) -> io::Result<()> {
        let app = Arc::new(self);
        server.serve(move |request: Request| app.handle(request))
    }

    /// Binds the address and serves forever, as Express's `app.listen` does.
    pub fn listen(self, address: &str) -> io::Result<()> {
        let server = Server::bind(address, self.config)?;
        self.serve(server)
    }
}

impl Default for App {
    fn default() -> App {
        App::new()
    }
}
