import { defineConfig } from "vite";
export default defineConfig({
  server: {
    proxy: {
      "/auth": "http://127.0.0.1:3917",
      "/api": "http://127.0.0.1:3917",
    },
  },
});
