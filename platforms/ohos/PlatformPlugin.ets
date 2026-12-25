import { common } from '@kit.AbilityKit'
import { UIContext } from '@kit.ArkUI'
import { abilityAccessCtrl, Permissions, bundleManager } from '@kit.AbilityKit'
import { notificationManager } from '@kit.NotificationKit'
import { geoLocationManager } from '@kit.LocationKit'
import { access } from '@kit.ConnectivityKit'
interface Query { op:string; permission:string; permissions:string[] }
function scopes(name:string): Permissions[] {
  const keys:Record<string, string> = {
    'camera':'CAMERA', 'microphone':'MICROPHONE', 'speech':'MICROPHONE', 'contacts':'READ_CONTACTS',
    'calendar':'READ_CALENDAR WRITE_CALENDAR','calendarFullAccess':'READ_CALENDAR WRITE_CALENDAR',
    'calendarWriteOnly':'WRITE_CALENDAR','photos':'READ_IMAGEVIDEO','videos':'READ_IMAGEVIDEO',
    'photosAddOnly':'WRITE_IMAGEVIDEO', 'audio':'READ_AUDIO','mediaLibrary':'READ_MEDIA',
    'location':'APPROXIMATELY_LOCATION LOCATION','locationWhenInUse':'APPROXIMATELY_LOCATION LOCATION',
    'locationAlways':'LOCATION_IN_BACKGROUND','activityRecognition':'ACTIVITY_MOTION','sensors':'ACCELEROMETER',
    'bluetooth':'ACCESS_BLUETOOTH','bluetoothScan':'ACCESS_BLUETOOTH','bluetoothConnect':'ACCESS_BLUETOOTH',
    'bluetoothAdvertise':'ACCESS_BLUETOOTH','nearbyWifiDevices':'GET_WIFI_INFO','accessNotificationPolicy':'ACCESS_NOTIFICATION_POLICY'
  }
  if (name.startsWith('ohos.permission.')) return [name as Permissions]
  return keys[name] ? keys[name].split(' ').map((s:string):Permissions=> ('ohos.permission.' + s) as Permissions) : []
}
export async function invoke(method: string,args:Object[],context:common.UIAbilityContext,ui:UIContext):Promise<Object|null>{
  const r=args[0] as Query
  if(r.op==='settings'){
    await context.startAbility({bundleName:'com.huawei.hmos.settings',abilityName:'com.huawei.hmos.settings.MainAbility',uri:'application_info_entry',parameters:{pushParams:context.abilityInfo.bundleName}})
    return true
  }
  if (r.op==='rationale') return false
  if (r.op==='service'){
    if(r.permission.startsWith('location'))return geoLocationManager.isLocationEnabled()?'enabled':'disabled'
    if(r.permission.startsWith('bluetooth'))return access.getState()===access.BluetoothState.STATE_ON?'enabled':'disabled'
    return 'notApplicable'
  }
  const manager=abilityAccessCtrl.createAtManager()
  const info=await bundleManager.getBundleInfoForSelf(bundleManager.BundleFlag.GET_BUNDLE_INFO_WITH_APPLICATION)
  const token=info.appInfo.accessTokenId
  const keys: Permissions[]=[]
  for (const p of r.permissions) {
    for (const scope of scopes(p)) if (!keys.includes(scope)) keys.push(scope)
  }
  const checks:Record<string,number>={}
  if (r.op==='request'&&keys.length>0) {
    const auth=await manager.requestPermissionsFromUser(context,keys)
    auth.permissions.forEach((key:string,i:number)=>{checks[key]=auth.authResults[i]})
  } else {
    for (const key of keys) checks[key]=await manager.checkAccessToken(token,key)
  }
  const out:string[]=[]
  for (const p of r.permissions) {
    if (p==='notification') {
      if (r.op==='request') {try {await notificationManager.requestEnableNotification(context)}catch (_) {}}
      out.push(await notificationManager.isNotificationEnabled()?'granted':'denied')
    } else {
      const codes=scopes(p).map((s:Permissions):number=>checks[s])
      if(codes.length===0)out.push('unsupported')
      else if(codes.every((c:number):boolean=>c===0))out.push('granted')
      else if(codes.includes(0))out.push('limited')
      else if(codes.includes(2))out.push('invalid')
      else out.push('denied')
    }
  }
  return out
}
