const scopes: Record<string, string> = {
  camera: "scope.camera",
  microphone: "scope.record",
  location: "scope.userLocation",
  locationWhenInUse: "scope.userLocation",
  locationAlways: "scope.userLocationBackground",
  photosAddOnly: "scope.writePhotosAlbum",
  bluetooth: "scope.bluetooth",
  activityRecognition: "scope.werun",
};
export async function invoke(r: {
  op: string;
  permissions: string[];
  permission: string;
}): Promise<boolean | string | string[]> {
  if (r.op === "settings") {
    await wx.openSetting({});
    return true;
  }
  if (r.op === "rationale") return false;
  if (r.op === "service") return "notApplicable";
  const auth = (await wx.getSetting({})).authSetting as Record<string, boolean>;
  const statuses: string[] = [];
  for (const p of r.permissions) {
    const scope = scopes[p] || (p.startsWith("scope.") ? p : "");
    if (!scope) {
      statuses.push("unsupported");
      continue;
    }
    if (r.op === "request" && !auth[scope])
      try {
        await wx.authorize({ scope });
        auth[scope] = true;
      } catch {
        auth[scope] = false;
      }
    statuses.push(
      auth[scope] === true
        ? "granted"
        : auth[scope] === false
          ? "permanentlyDenied"
          : "denied",
    );
  }
  return statuses;
}
