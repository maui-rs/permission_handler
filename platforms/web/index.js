const aliases = {
  location: "geolocation",
  locationWhenInUse: "geolocation",
  notification: "notifications",
  storage: "persistent-storage",
  sensors: "accelerometer",
  speech: "microphone",
};
async function permission(key, request) {
  const name = aliases[key] || key;
  try {
    if (!request) {
      if (name === "notifications" && globalThis.Notification)
        return Notification.permission === "granted"
          ? "granted"
          : Notification.permission === "denied"
            ? "permanentlyDenied"
            : "denied";
      const { state } = await navigator.permissions.query({ name });
      return state === "granted"
        ? "granted"
        : state === "denied"
          ? "permanentlyDenied"
          : "denied";
    }
    switch (name) {
      case "camera":
      case "microphone": {
        if (!navigator.mediaDevices) return "unsupported";
        const stream = await navigator.mediaDevices.getUserMedia({
          audio: name === "microphone",
          video: name === "camera",
        });
        stream.getTracks().forEach((t) => t.stop());
        return "granted";
      }
      case "geolocation":
        if (!navigator.geolocation) return "unsupported";
        await new Promise((res, rej) =>
          navigator.geolocation.getCurrentPosition(res, rej, {
            timeout: 15000,
          }),
        );
        return "granted";
      case "notifications":
        if (!globalThis.Notification) return "unsupported";
        await Notification.requestPermission();
        return permission(key, false);
      case "persistent-storage":
        return (await navigator.storage.persist()) ? "granted" : "denied";
      default:
        return permission(key, false);
    }
  } catch (e) {
    return e.name === "NotAllowedError" || e.code === 1
      ? "permanentlyDenied"
      : e.name === "TypeError"
        ? "unsupported"
        : "denied";
  }
}
export async function invoke(input) {
  const r = JSON.parse(input);
  if (r.op === "settings" || r.op === "rationale") return "false";
  if (r.op === "service")
    return JSON.stringify(
      r.permission.startsWith("location")
        ? navigator.geolocation
          ? "enabled"
          : "disabled"
        : "notApplicable",
    );
  const out = [];
  for (const p of r.permissions)
    out.push(await permission(p, r.op === "request"));
  return JSON.stringify(out);
}
