package app;

import com.fasterxml.jackson.databind.DeserializationFeature;
import com.fasterxml.jackson.databind.ObjectMapper;
import io.javalin.Javalin;
import io.javalin.http.Context;
import io.javalin.http.HttpStatus;
import io.javalin.http.staticfiles.Location;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.regex.Pattern;

public final class App {
    static final int MAX_BODY = 16 * 1024;
    static final long WINDOW_MS = 60_000;
    static final int LIMIT = 5;
    static final Pattern EMAIL = Pattern.compile("^[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9.-]{1,190}\\.[A-Za-z]{2,}$");
    static final Map<String, String> HEADERS = Map.of(
        "Content-Security-Policy", "default-src 'none'; style-src 'self'; img-src 'self' https:; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        "Strict-Transport-Security", "max-age=63072000; includeSubDomains",
        "X-Content-Type-Options", "nosniff",
        "Referrer-Policy", "no-referrer",
        "Permissions-Policy", "camera=(), microphone=(), geolocation=()",
        "Cross-Origin-Opener-Policy", "same-origin",
        "Cross-Origin-Resource-Policy", "same-origin");
    static final ObjectMapper JSON = new ObjectMapper().enable(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES);

    record Contact(String name, String email, String message) {
        boolean valid() {
            return name != null && email != null && message != null
                && between(name.strip().length(), 1, 100)
                && between(message.strip().length(), 1, 5000)
                && EMAIL.matcher(email.strip()).matches();
        }

        private static boolean between(int value, int min, int max) {
            return value >= min && value <= max;
        }
    }

    private final Map<String, Deque<Long>> hits = new ConcurrentHashMap<>();

    boolean allow(String client) {
        long now = System.currentTimeMillis();
        Deque<Long> window = hits.computeIfAbsent(client, k -> new ArrayDeque<>());
        synchronized (window) {
            while (!window.isEmpty() && now - window.peekFirst() > WINDOW_MS) {
                window.pollFirst();
            }
            if (window.size() >= LIMIT) {
                return false;
            }
            window.addLast(now);
            return true;
        }
    }

    void contact(Context ctx) {
        Contact body;
        try {
            body = JSON.readValue(ctx.body(), Contact.class);
        } catch (Exception e) {
            ctx.status(HttpStatus.UNPROCESSABLE_CONTENT).json(Map.of("error", "invalid"));
            return;
        }
        if (body == null || !body.valid()) {
            ctx.status(HttpStatus.UNPROCESSABLE_CONTENT).json(Map.of("error", "invalid"));
        } else if (!allow(ctx.ip())) {
            ctx.status(HttpStatus.TOO_MANY_REQUESTS).json(Map.of("error", "too_many_requests"));
        } else {
            ctx.status(HttpStatus.ACCEPTED).json(Map.of("status", "received"));
        }
    }

    public static Javalin create(String host, int port) {
        App app = new App();
        return Javalin.create(config -> {
            config.startup.showJavalinBanner = false;
            config.jetty.host = host;
            config.jetty.port = port;
            config.http.maxRequestSize = MAX_BODY;
            config.staticFiles.add(files -> {
                files.hostedPath = "/";
                files.directory = "/public";
                files.location = Location.CLASSPATH;
            });
            config.routes.after(ctx -> HEADERS.forEach(ctx::header));
            config.routes.get("/api/health", ctx -> ctx.json(Map.of("status", "ok")));
            config.routes.post("/api/contact", app::contact);
        });
    }

    public static void main(String[] args) {
        int port = Integer.parseInt(System.getenv().getOrDefault("PORT", "8080"));
        create("0.0.0.0", port).start();
    }
}
