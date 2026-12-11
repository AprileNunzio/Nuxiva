package app;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.javalin.Javalin;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

class AppTest {
    static Javalin server;
    static final HttpClient CLIENT = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();

    @BeforeAll
    static void start() {
        server = App.create("127.0.0.1", 0).start();
    }

    @AfterAll
    static void stop() {
        server.stop();
    }

    static HttpResponse<String> send(HttpRequest.Builder builder, String path) throws Exception {
        return CLIENT.send(builder.uri(URI.create("http://127.0.0.1:" + server.port() + path)).build(), HttpResponse.BodyHandlers.ofString());
    }

    static HttpResponse<String> post(String body) throws Exception {
        return send(HttpRequest.newBuilder().header("Content-Type", "application/json").POST(HttpRequest.BodyPublishers.ofString(body)), "/api/contact");
    }

    @Test
    void homeHasSecurityHeaders() throws Exception {
        HttpResponse<String> response = send(HttpRequest.newBuilder().GET(), "/");
        assertEquals(200, response.statusCode());
        assertTrue(response.headers().firstValue("Content-Security-Policy").orElse("").contains("default-src 'none'"));
        assertEquals("nosniff", response.headers().firstValue("X-Content-Type-Options").orElse(""));
    }

    @Test
    void contactIsValidated() throws Exception {
        assertEquals(202, post("{\"name\":\"Anna\",\"email\":\"anna@example.com\",\"message\":\"Ciao\"}").statusCode());
        assertEquals(422, post("{\"name\":\"Anna\",\"email\":\"nope\",\"message\":\"Ciao\"}").statusCode());
        assertEquals(422, post("{\"name\":\"Anna\",\"email\":\"anna@example.com\",\"message\":\"Ciao\",\"x\":1}").statusCode());
    }

    @Test
    void limiterBlocksBursts() {
        App app = new App();
        for (int i = 0; i < App.LIMIT; i++) {
            assertTrue(app.allow("1.2.3.4"));
        }
        assertFalse(app.allow("1.2.3.4"));
    }
}
