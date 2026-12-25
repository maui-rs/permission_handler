import Foundation
import UserNotifications

typealias Completion = @convention(c) (UInt64, UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void
enum Failure: LocalizedError {
  case message(String)
  var errorDescription: String? {
    switch self {
    case .message(let value): return value
    }
  }
}

@_cdecl("maui_permission_handler_invoke")
func invoke(_ id: UInt64, _ input: UnsafePointer<CChar>, _ finish: @escaping Completion) {
  let data = Data(String(cString: input).utf8)
  let reply: (Any?, Error?) -> Void = { result, error in
    do {
      if let error = error { throw error }
      let encoded = try JSONSerialization.data(
        withJSONObject: result ?? NSNull(), options: [.fragmentsAllowed])
      String(decoding: encoded, as: UTF8.self).withCString { finish(id, $0, nil) }
    } catch {
      error.localizedDescription.withCString { finish(id, nil, $0) }
    }
  }
  do {
    guard let args = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
      throw Failure.message("Invalid plugin arguments")
    }
    try handle(args, reply)
  } catch { reply(nil, error) }
}
#if os(iOS) || os(macOS)
  import AVFoundation
  import Photos
  import Contacts
  import EventKit
  import Speech
  import CoreBluetooth
  import CoreLocation
  import CoreMotion
  #if os(iOS)
    import AppTrackingTransparency
    import Intents
    import MediaPlayer
    import UIKit
  #else
    import AppKit
  #endif

  private final class Location: NSObject, CLLocationManagerDelegate {
    static let shared = Location()
    let manager = CLLocationManager()
    var pending: ((String) -> Void)?
    var background = false
    override init() {
      super.init()
      manager.delegate = self
    }
    func status(_ always: Bool) -> String {
      switch manager.authorizationStatus {
      case .authorizedAlways: return "granted"
      case .authorizedWhenInUse: return always ? "limited" : "granted"
      case .denied: return "permanentlyDenied"
      case .restricted: return "restricted"
      default: return "denied"
      }
    }
    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
      if manager.authorizationStatus != .notDetermined {
        let f = pending
        pending = nil
        f?(status(background))
      }
    }
  }
  private final class Radio: NSObject, CBCentralManagerDelegate {
    static let shared = Radio()
    var manager: CBCentralManager?
    var callbacks: [(CBManagerState) -> Void] = []
    func read(_ f: @escaping (CBManagerState) -> Void) {
      if let m = manager, m.state != .unknown {
        f(m.state)
        return
      }
      callbacks.append(f)
      if manager == nil {
        manager = CBCentralManager(
          delegate: self, queue: nil, options: [CBCentralManagerOptionShowPowerAlertKey: false])
      }
    }
    func centralManagerDidUpdateState(_ central: CBCentralManager) {
      let items = callbacks
      callbacks.removeAll()
      items.forEach { $0(central.state) }
    }
  }
  private func access(_ permission: String, _ ask: Bool, _ send: @escaping (String) -> Void) {
    func status(_ raw: Int) -> String {
      switch raw {
      case 1: return "restricted"
      case 2: return "permanentlyDenied"
      case 3: return "granted"
      case 4: return "limited"
      default: return "denied"
      }
    }
    func declared(_ key: String) -> Bool {
      if Bundle.main.object(forInfoDictionaryKey: key) == nil {
        send("invalid")
        return false
      }
      return true
    }
    switch permission {
    case "microphone", "camera":
      let camera = permission == "camera"
      let type: AVMediaType = camera ? .video : .audio
      let current = AVCaptureDevice.authorizationStatus(for: type)
      if ask && current == .notDetermined {
        guard declared(camera ? "NSCameraUsageDescription" : "NSMicrophoneUsageDescription") else {
          return
        }
        AVCaptureDevice.requestAccess(for: type) { _ in
          send(status(AVCaptureDevice.authorizationStatus(for: type).rawValue))
        }
      } else {
        send(status(current.rawValue))
      }
    case "photos", "photosAddOnly", "videos":
      let level: PHAccessLevel = permission == "photosAddOnly" ? .addOnly : .readWrite
      if ask {
        guard
          declared(
            level == .addOnly
              ? "NSPhotoLibraryAddUsageDescription" : "NSPhotoLibraryUsageDescription")
        else { return }
        PHPhotoLibrary.requestAuthorization(for: level) { send(status($0.rawValue)) }
      } else {
        send(status(PHPhotoLibrary.authorizationStatus(for: level).rawValue))
      }
    case "contacts":
      let s = CNContactStore.authorizationStatus(for: .contacts)
      if ask && s == .notDetermined {
        guard declared("NSContactsUsageDescription") else { return }
        CNContactStore().requestAccess(for: .contacts) { _, _ in
          send(status(CNContactStore.authorizationStatus(for: .contacts).rawValue))
        }
      } else {
        send(status(s.rawValue))
      }
    case "calendar", "calendarWriteOnly", "calendarFullAccess", "reminders":
      let reminders = permission == "reminders"
      let type: EKEntityType = reminders ? .reminder : .event
      let store = EKEventStore()
      let current = EKEventStore.authorizationStatus(for: type)
      if !ask {
        send(
          current.rawValue == 4 && permission == "calendarWriteOnly"
            ? "granted" : status(current.rawValue))
        return
      }
      let block: (Bool, Error?) -> Void = { ok, _ in
        send(ok ? "granted" : status(EKEventStore.authorizationStatus(for: type).rawValue))
      }
      if #available(iOS 17.0, macOS 14.0, *) {
        if reminders {
          guard declared("NSRemindersFullAccessUsageDescription") else { return }
          store.requestFullAccessToReminders(completion: block)
        } else if permission == "calendarWriteOnly" {
          guard declared("NSCalendarsWriteOnlyAccessUsageDescription") else { return }
          store.requestWriteOnlyAccessToEvents(completion: block)
        } else {
          guard declared("NSCalendarsFullAccessUsageDescription") else { return }
          store.requestFullAccessToEvents(completion: block)
        }
      } else {
        guard declared(reminders ? "NSRemindersUsageDescription" : "NSCalendarsUsageDescription")
        else { return }
        store.requestAccess(to: type, completion: block)
      }
    case "speech":
      func speech(_ s: SFSpeechRecognizerAuthorizationStatus) {
        send(
          s == .denied
            ? "permanentlyDenied"
            : s == .restricted ? "restricted" : s == .authorized ? "granted" : "denied")
      }
      if ask {
        guard declared("NSSpeechRecognitionUsageDescription") else { return }
        SFSpeechRecognizer.requestAuthorization(speech)
      } else {
        speech(SFSpeechRecognizer.authorizationStatus())
      }
    case "location", "locationWhenInUse", "locationAlways":
      let l = Location.shared
      let always = permission == "locationAlways"
      if !ask || l.status(always) != "denied" && l.status(always) != "limited" {
        send(l.status(always))
        return
      }
      #if os(iOS)
        guard declared("NSLocationWhenInUseUsageDescription") else { return }
        if always && !declared("NSLocationAlwaysAndWhenInUseUsageDescription") { return }
      #else
        guard declared("NSLocationUsageDescription") else { return }
      #endif
      l.pending = send
      l.background = always
      #if os(iOS)
        if always {
          l.manager.requestAlwaysAuthorization()
        } else {
          l.manager.requestWhenInUseAuthorization()
        }
      #else
        l.manager.requestAlwaysAuthorization()
      #endif
    case "bluetooth", "bluetoothScan", "bluetoothConnect", "bluetoothAdvertise":
      if ask && CBManager.authorization == .notDetermined {
        guard declared("NSBluetoothAlwaysUsageDescription") else { return }
        Radio.shared.read { _ in send(status(Int(CBManager.authorization.rawValue))) }
      } else {
        send(status(Int(CBManager.authorization.rawValue)))
      }
    #if os(iOS)
      case "assistant":
        func answer(_ status: INSiriAuthorizationStatus) {
          switch status {
          case .authorized: send("granted")
          case .restricted: send("restricted")
          case .denied: send("permanentlyDenied")
          default: send("denied")
          }
        }
        let current = INPreferences.siriAuthorizationStatus()
        if ask && current == .notDetermined {
          guard declared("NSSiriUsageDescription") else { return }
          INPreferences.requestSiriAuthorization(answer)
        } else { answer(current) }
      case "appTrackingTransparency":
        if ask {
          guard declared("NSUserTrackingUsageDescription") else { return }
          ATTrackingManager.requestTrackingAuthorization { send(status(Int($0.rawValue))) }
        } else {
          send(status(Int(ATTrackingManager.trackingAuthorizationStatus.rawValue)))
        }
      case "mediaLibrary", "audio":
        if ask {
          guard declared("NSAppleMusicUsageDescription") else { return }
          MPMediaLibrary.requestAuthorization { send(status($0.rawValue)) }
        } else {
          send(status(MPMediaLibrary.authorizationStatus().rawValue))
        }
      case "activityRecognition", "sensors", "sensorsAlways":
        if !CMMotionActivityManager.isActivityAvailable() {
          send("unsupported")
          return
        }
        if ask {
          guard declared("NSMotionUsageDescription") else { return }
          let activity = CMMotionActivityManager()
          activity.queryActivityStarting(
            from: Date(timeIntervalSinceNow: -1), to: Date(), to: .main
          ) { _, _ in
            _ = activity
            send(status(CMMotionActivityManager.authorizationStatus().rawValue))
          }
        } else {
          send(status(CMMotionActivityManager.authorizationStatus().rawValue))
        }
      case "backgroundRefresh":
        switch UIApplication.shared.backgroundRefreshStatus {
        case .available: send("granted")
        case .restricted: send("restricted")
        default: send("denied")
        }
    #endif
    default: send("unsupported")
    }
  }
#endif
private func single(_ p: String, _ request: Bool, _ send: @escaping (String) -> Void) {
  if p == "notification" || p == "criticalAlerts" {
    #if os(tvOS)
      if p == "criticalAlerts" {
        send("unsupported")
        return
      }
    #endif
    guard Bundle.main.bundleIdentifier != nil else {
      send("invalid")
      return
    }
    let center = UNUserNotificationCenter.current()
    func read() {
      center.getNotificationSettings { settings in
        #if !os(tvOS)
          if p == "criticalAlerts" {
            send(settings.criticalAlertSetting == .enabled ? "granted" : "denied")
            return
          }
        #endif
        switch settings.authorizationStatus {
        case .authorized: send("granted")
        case .denied: send("permanentlyDenied")
        case .provisional: send("provisional")
        default: send("denied")
        }
      }
    }
    if request {
      var opts: UNAuthorizationOptions = [.alert, .sound, .badge]
      if p == "criticalAlerts" { opts.insert(.criticalAlert) }
      center.requestAuthorization(options: opts) { _, _ in read() }
    } else {
      read()
    }
    return
  }
  #if os(macOS) || os(iOS)
    access(p, request, send)
  #else
    send("unsupported")
  #endif
}

private func handle(_ r: [String: Any], _ done: @escaping (Any?, Error?) -> Void) throws {
  let op = r["op"] as? String
  switch op {
  case "settings":
    #if os(iOS)
      UIApplication.shared.open(URL(string: UIApplication.openSettingsURLString)!) { done($0, nil) }
    #elseif os(macOS)
      done(
        NSWorkspace.shared.open(
          URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy")!), nil)
    #else
      done(false, nil)
    #endif
  case "rationale": done(false, nil)
  case "service":
    #if os(iOS)
      if r["permission"] as? String == "phone" {
        done(UIApplication.shared.canOpenURL(URL(string: "tel:")!) ? "enabled" : "disabled", nil)
        return
      }
    #endif
    #if os(macOS) || os(iOS)
      let p = r["permission"] as? String ?? ""
      if p.hasPrefix("location") {
        done(CLLocationManager.locationServicesEnabled() ? "enabled" : "disabled", nil)
        return
      }
      if p.hasPrefix("bluetooth") && CBManager.authorization == .allowedAlways {
        Radio.shared.read { done($0 == .poweredOn ? "enabled" : "disabled", nil) }
        return
      }
    #endif
    done("notApplicable", nil)
  default:
    let list = r["permissions"] as? [String] ?? []
    var results: [String] = []
    func process() {
      if results.count == list.count {
        done(results, nil)
        return
      }
      single(list[results.count], op == "request") { value in
        DispatchQueue.main.async {
          results.append(value)
          process()
        }
      }
    }
    process()
  }
}
