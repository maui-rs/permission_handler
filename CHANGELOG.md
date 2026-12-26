## 1.0.1

- Stop further Android permission prompts when a batch request is cancelled.
- Recheck permissions without prompting when the app resumes or a desktop window regains focus.
- Defer refreshes until an open permission request completes or is cancelled.
- Keep the latest permission changes when a queue fills and close subscriptions on unload.

## 1.0.0

- Added single and batch permission checks and requests.
- Added service status, rationale checks, change events and app settings.
- Added native HarmonyOS permission identifiers.
- Refresh observed permissions after returning from settings.
- Support Siri authorization on iOS and remember permanent denials on Android.
