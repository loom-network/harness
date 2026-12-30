package dev.harness.backend;

import com.google.gson.Gson;
import com.google.gson.JsonParseException;
import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Control implements AutoCloseable {
  private final UUID boot = UUID.randomUUID();
  private final Gson gson = new Gson();
  private final Admissions admissions = new Admissions();
  private final HttpServer http;
  private final ExecutorService workers = Executors.newFixedThreadPool(4);
  private final Settings settings;
  private final String adapter;
  private final List<String> capabilities;
  private final Platform platform;
  private final byte[] authorization;

  public Control(Settings settings, String adapter, List<String> capabilities, Platform platform)
      throws IOException {
    this.settings = settings;
    this.adapter = adapter;
    this.capabilities = List.copyOf(capabilities);
    this.platform = platform;
    authorization = ("Bearer " + settings.secret()).getBytes(StandardCharsets.UTF_8);
    http = HttpServer.create(new InetSocketAddress("127.0.0.1", settings.port()), 16);
    http.createContext("/", this::handle);
    http.setExecutor(workers);
    http.start();
  }

  public Admission claim(UUID ticket, UUID player, String name) {
    return admissions.claim(ticket, player, name);
  }

  public boolean activate(UUID player, UUID ticket) {
    return admissions.activate(player, ticket);
  }

  public void departed(UUID player) {
    admissions.departed(player);
  }

  private void handle(HttpExchange exchange) throws IOException {
    try (exchange) {
      String header = exchange.getRequestHeaders().getFirst("Authorization");
      if (!"POST".equals(exchange.getRequestMethod())
          || header == null
          || !MessageDigest.isEqual(authorization, header.getBytes(StandardCharsets.UTF_8))) {
        exchange.sendResponseHeaders(403, -1);
        return;
      }
      byte[] body = exchange.getRequestBody().readNBytes(65537);
      if (body.length > 65536) {
        exchange.sendResponseHeaders(413, -1);
        return;
      }
      try {
        String route = exchange.getRequestURI().getPath();
        var request = gson.fromJson(new String(body, StandardCharsets.UTF_8), Admission.class);
        var result = platform.onMain(() -> dispatch(route, request)).get(2, TimeUnit.SECONDS);
        byte[] data = gson.toJson(result).getBytes(StandardCharsets.UTF_8);
        exchange.getResponseHeaders().set("Content-Type", "application/json");
        exchange.sendResponseHeaders(200, data.length);
        exchange.getResponseBody().write(data);
      } catch (JsonParseException exception) {
        exchange.sendResponseHeaders(400, -1);
      } catch (ExecutionException | TimeoutException exception) {
        exchange.sendResponseHeaders(503, -1);
      } catch (InterruptedException exception) {
        Thread.currentThread().interrupt();
      }
    }
  }

  private Object dispatch(String route, Admission request) {
    if (route.equals("/health")) {
      return Health.sample(
          settings.id(), adapter, boot, capabilities, platform.status(), admissions);
    }
    if (request == null || !boot.equals(request.boot())) {
      return "Backend restarted";
    }
    return switch (route) {
      case "/reserve" -> admissions.reserve(request, platform.status());
      case "/commit" -> admissions.commit(request);
      case "/cancel" -> admissions.cancel(request);
      case "/drain" -> admissions.drain(true);
      case "/reopen" -> admissions.drain(false);
      case "/permissions" ->
          admissions.owns(request) ? platform.access(request.player()) : Platform.Access.denied();
      case "/release" -> release(request);
      default -> "Unsupported backend capability";
    };
  }

  private String release(Admission request) {
    if (admissions.owns(request)) {
      platform.disconnect(request.player());
    }
    return "ok";
  }

  @Override
  public void close() {
    http.stop(0);
    workers.shutdownNow();
  }
}
