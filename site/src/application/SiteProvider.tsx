import type { ReactNode } from "react";
import { SiteContext } from "./site-context";
import type { SiteRuntime } from "./site-contract";

type Props = {
	runtime: SiteRuntime;
	children: ReactNode;
};

export function SiteProvider({ runtime, children }: Props) {
	return (
		<SiteContext.Provider value={runtime}>{children}</SiteContext.Provider>
	);
}
