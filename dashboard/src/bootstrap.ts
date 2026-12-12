import { detectModule } from "./module";

// Resolve the controller port before Zashboard creates its first API session.
detectModule().finally(() => import("./main"));
