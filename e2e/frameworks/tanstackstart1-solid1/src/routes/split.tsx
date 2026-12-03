import { createFileRoute } from "@tanstack/solid-router";
import { style } from "stillwind/solid";

export const Route = createFileRoute("/split")({
  component: () => (
    <div data-testid="split-route" {...style("m-[31px] text-[#aa0000]")}>
      Split route
    </div>
  ),
});
