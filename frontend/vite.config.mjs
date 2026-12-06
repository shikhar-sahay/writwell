import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const frontendPath = fileURLToPath(new URL("./", import.meta.url));
const brandPath = fileURLToPath(new URL("../assets/brand/", import.meta.url));

export default defineConfig({
  server: {
    fs: {
      allow: [frontendPath, brandPath],
    },
  },
});
