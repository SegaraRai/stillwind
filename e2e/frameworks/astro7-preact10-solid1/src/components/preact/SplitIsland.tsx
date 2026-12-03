import { style } from "stillwind/preact";

export default function SplitIsland() {
  return (
    <div data-testid="split-island" {...style("m-[37px] text-[#bb0000]")}>
      Client-only island
    </div>
  );
}
