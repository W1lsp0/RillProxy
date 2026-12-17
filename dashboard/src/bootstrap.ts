import { detectModule } from "./module";

// Resolve the controller port before RillProxy creates its first API session.
detectModule().finally(() => import("./main"));
