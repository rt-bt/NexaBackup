import type { CapacitorConfig } from "@capacitor/cli";

const config: CapacitorConfig = {
  appId: "com.nexabackup.mobile",
  appName: "NexaBackup",
  webDir: "dist",
  android: {
    allowMixedContent: true,
  },
};

export default config;
