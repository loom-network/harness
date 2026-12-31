import { useMutation } from "@tanstack/react-query";
import { Link, Outlet, useRouterState } from "@tanstack/react-router";
import {
  Activity,
  Bell,
  Boxes,
  ChevronDown,
  Layers,
  LogOut,
  Map,
  Monitor,
  PanelsTopLeft,
  Route,
  ScrollText,
  Users,
} from "lucide-react";
import { api } from "@/api";
import type { Viewer } from "@/contract";
import { formatDate } from "@/lib/format";
import { changeViewer } from "@/lib/queries";
import { Brand } from "./brand";
import { NetworkProvider } from "./network";
import { Button } from "./ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";

const navigation = [
  { to: "/", name: "Overview", icon: PanelsTopLeft },
  { to: "/servers", name: "Servers", icon: Layers },
  { to: "/players", name: "Players", icon: Users },
  { to: "/routing", name: "Routing", icon: Route },
  { to: "/statistics", name: "Statistics", icon: Activity },
  { to: "/regions", name: "Regions", icon: Map },
  { to: "/addons", name: "Addons", icon: Boxes },
  { to: "/incidents", name: "Incidents", icon: Bell },
  { to: "/audit", name: "Audit", icon: ScrollText },
] as const;

function Account({ viewer }: { viewer: Viewer }) {
  const signOut = useMutation({
    mutationFn: api.logout,
    onSuccess: () => changeViewer(null),
  });
  return (
    <div className="ml-auto">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button type="button" variant="ghost" className="pr-1">
            <span className="grid size-7 place-items-center rounded bg-foreground font-mono text-xs text-card">
              {viewer.name.slice(0, 2).toUpperCase()}
            </span>
            <span className="hidden sm:inline">{viewer.name}</span>
            <ChevronDown className="text-muted-foreground" aria-hidden />
            <span className="sr-only">Account menu</span>
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent className="w-60" align="end" sideOffset={8}>
          <DropdownMenuLabel>
            <span className="block truncate">{viewer.name}</span>
            <span className="mt-1 block text-xs font-normal text-muted-foreground">
              {viewer.manage ? "Manager" : "Viewer"} · Expires {formatDate(viewer.expiresAt)}
            </span>
          </DropdownMenuLabel>
          <DropdownMenuSeparator />
          {viewer.manage && (
            <DropdownMenuItem asChild>
              <Link to="/audit" search={{ view: "sessions" }}>
                <Monitor aria-hidden /> Browser sessions
              </Link>
            </DropdownMenuItem>
          )}
          <DropdownMenuItem asChild>
            <Link to="/status">
              <Activity aria-hidden /> Public status
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem disabled={signOut.isPending} onSelect={() => signOut.mutate()}>
            <LogOut aria-hidden /> Sign out
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {signOut.error && (
        <p role="alert" className="text-destructive text-xs">
          Sign out failed. Try again.
        </p>
      )}
    </div>
  );
}

export function Shell({ viewer }: { viewer: Viewer }) {
  const path = useRouterState({ select: (state) => state.location.pathname });
  const links = navigation.filter(({ to }) => viewer.manage || to !== "/audit");
  const secondary = links.slice(3);
  const current = secondary.find(({ to }) => to === path);
  return (
    <>
      <header className="border-b bg-card">
        <a
          href="#content"
          className="sr-only focus:fixed focus:z-50 focus:bg-card focus:p-3 focus:not-sr-only"
        >
          Skip to content
        </a>
        <div className="bounds flex flex-wrap items-center justify-between lg:gap-x-7 xl:gap-x-11">
          <Brand className="h-16" />
          <nav
            aria-label="Dashboard"
            className="order-3 flex w-full justify-between gap-2 sm:gap-5 lg:order-none lg:w-auto xl:gap-7"
          >
            {links.map(({ to, name, icon: Icon }, index) => (
              <Link
                key={to}
                to={to}
                className={"app-tab lg:h-16" + (index > 2 ? " max-sm:hidden" : "")}
                activeOptions={{ exact: true, includeSearch: false }}
              >
                <Icon size={16} className="hidden md:block lg:hidden xl:block" aria-hidden />
                {name}
              </Link>
            ))}
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <button
                  type="button"
                  className="app-tab sm:hidden"
                  aria-current={current ? "page" : undefined}
                >
                  {current?.name || "More"} <ChevronDown size={14} aria-hidden />
                </button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                {secondary.map(({ to, name, icon: Icon }) => (
                  <DropdownMenuItem key={to} asChild>
                    <Link
                      to={to}
                      className="min-h-10"
                      activeOptions={{ exact: true, includeSearch: false }}
                    >
                      <Icon aria-hidden />
                      {name}
                    </Link>
                  </DropdownMenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
          </nav>
          <Account viewer={viewer} />
        </div>
      </header>
      <main id="content" className="bounds pb-14">
        <NetworkProvider viewer={viewer}>
          <Outlet />
        </NetworkProvider>
      </main>
    </>
  );
}
