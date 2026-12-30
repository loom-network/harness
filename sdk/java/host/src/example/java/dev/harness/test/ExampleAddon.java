package dev.harness.test;

import com.google.gson.JsonPrimitive;
import dev.harness.api.Addon;
import dev.harness.api.Commands;
import dev.harness.api.Event;
import dev.harness.api.Response;
import dev.harness.api.store.Field;
import dev.harness.api.store.Id;
import dev.harness.api.store.Model;
import dev.harness.api.store.Ref;

/** Exercises command registration, state, explicit routing and host failure isolation. */
public final class ExampleAddon implements Addon {
  @Model("places")
  private record Place(@Id String id, @Field String label) {}

  @Model("visits")
  private record Visit(
      @Id String id,
      @Field(index = true) String name,
      @Field int count,
      @Ref(Place.class) String placeId,
      Place place) {}

  /** Creates the test provider. */
  public ExampleAddon() {}

  @Override
  public void register(Commands commands) {
    commands
        .literal("visit")
        .executes(
            (event, reply) -> {
              var visits = reply.db(Visit.class);
              var id = event.player().toString();
              var previous = visits.findById(id, "place");
              int count = previous.map(Visit::count).orElse(0) + 1;
              if (previous.isPresent() && !previous.get().place().label().equals(event.server())) {
                throw new IllegalStateException("Missing place");
              }
              reply.db(Place.class).save(new Place(event.server(), event.server()));
              visits.save(new Visit(id, event.name(), count, event.server(), null));
              reply.notice("Visit " + count);
              return count;
            });
    var root = commands.literal("example").executes(this::welcome);
    root.integer("amount", 1, 5).executes(this::welcome);
    root.literal("fail")
        .executes(
            (event, feedback) -> {
              throw new IllegalStateException("Test exception");
            });
    commands
        .literal("restricted")
        .requires("admin")
        .executes(
            (event, reply) -> {
              if (!event.hasPermission("custom.permission")) {
                throw new IllegalStateException("Missing game operator permission");
              }
              return welcome(event, reply);
            });
    commands.literal("ex").redirect("example");
    commands
        .literal("colors")
        .argument("color", "word")
        .suggests(event -> java.util.List.of("green", "gold", "blue"))
        .executes((event, feedback) -> 1);
    commands.literal("each").argument("targets", "players").fork("who");
    commands
        .literal("who")
        .executes(
            (event, feedback) -> {
              feedback.notice("Target " + event.player("targets"));
              return 1;
            });
  }

  @Override
  public Response handle(Event event) {
    if (event.event() == Event.Type.LOGIN && event.argument().equals("example.test")) {
      return new Response().route("survival");
    }
    return new Response();
  }

  private int welcome(Event event, Response feedback) {
    int count = event.state() == null ? 0 : event.state().getAsInt();
    feedback
        .notice("Welcome " + event.name() + " " + (count + 1))
        .state(new JsonPrimitive(count + 1));
    return event.path().contains("amount") ? event.integer("amount") : 1;
  }
}
