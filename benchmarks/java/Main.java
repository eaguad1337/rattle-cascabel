import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.Executors;

/** The JDK's built-in HTTP server, on virtual threads. */
public class Main {
    static void send(HttpExchange exchange, String type, String body) throws IOException {
        byte[] bytes = body.getBytes(StandardCharsets.UTF_8);
        exchange.getResponseHeaders().set("Content-Type", type);
        exchange.sendResponseHeaders(200, bytes.length);
        exchange.getResponseBody().write(bytes);
        exchange.close();
    }

    public static void main(String[] args) throws IOException {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 3000), 1024);
        server.createContext("/hello/", exchange -> {
            String name = exchange.getRequestURI().getPath().substring("/hello/".length());
            send(exchange, "text/plain; charset=utf-8", "Hello, " + name + "!");
        });
        server.createContext("/json", exchange -> send(exchange, "application/json", "{\"message\":\"Hello, World!\"}"));
        server.setExecutor(Executors.newVirtualThreadPerTaskExecutor());
        server.start();
    }
}
