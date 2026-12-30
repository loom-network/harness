package dev.harness.api;

/**
 * A web project relative to addons/{addon-name}. A custom entry exports dev and build, plus start
 * for server-rendered production. Set output to serve static files after the build.
 */
public record WebApp(String framework, String root, String entry, String output, boolean spa) {
  /** Uses the project's Vite configuration and produces a static site. */
  public static WebApp vite(String root) {
    return new WebApp("vite", root, null, null, false);
  }

  /** Uses the project's Next.js configuration for development and production SSR. */
  public static WebApp next(String root) {
    return new WebApp("next", root, null, null, false);
  }

  /** Serves a prebuilt directory without invoking Node. */
  public static WebApp files(String root, String output) {
    return new WebApp("static", root, null, output, false);
  }

  /** Starts a custom server using the supplied JavaScript module. */
  public static WebApp server(String root, String entry) {
    return new WebApp("custom", root, entry, null, false);
  }
}
