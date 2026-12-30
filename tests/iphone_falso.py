"""Un iPhone de mentira para las pruebas: habla usbmux, lockdown y los servicios que usa korophoneperito.
Uso: iphone_falso.py SOCKET CASO      (bueno | malo | empresa | confiar | otro | mudo)"""
import json, os, plistlib, socket, struct, sys, threading

SOCK, CASO = sys.argv[1], sys.argv[2]
MALO, MUDO = CASO == "malo", CASO == "mudo"
UDID = "00008130-000A1B2C3D4E5F60"
SERVICIOS, intentos = {}, [0]
BASE = {"ProductType": "iPhone14,5" if CASO == "otro" else "iPhone16,2", "HardwareModel": "D84AP", "ProductVersion": "26.2", "DeviceName": "iPhone de \u202ePrueba <b>",
        "BuildVersion": "23C55", "ModelNumber": "NU793" if MALO else "MU793", "RegionInfo": "LL/A", "SerialNumber": "FAKE123456", "MLBSerialNumber": "FAKEMLB0001",
        "InternationalMobileEquipmentIdentity": "490154203237519" if MALO else "490154203237518", "InternationalMobileEquipmentIdentity2": "356938035643809",
        "BasebandVersion": "3.20.05", "ActivationState": "Activated", "PasswordProtected": MALO, "DeviceClass": "iPhone", "UniqueDeviceID": UDID}
if MUDO: BASE = {k: BASE[k] for k in ("ProductType", "ProductVersion", "DeviceName", "UniqueDeviceID", "DeviceClass")}
DOMINIOS = {("com.apple.disk_usage", "TotalDiskCapacity"): 256000000000, ("com.apple.fmip", "IsAssociated"): MALO, ("com.apple.mobile.chaperone", "DeviceIsChaperoned"): MALO}
REGISTRO = {
    "AppleSmartBattery": {"Serial": "" if MALO else "F8Y0000BATT", "CycleCount": 12 if MALO else 310, "BatteryData": {"DesignCapacity": 4422, "NominalChargeCapacity": 3400 if MALO else 4068}},
    "AppleH16CamIn": {"BackCameraModuleSerialNumString": "CAMB", "BackSuperWideCameraModuleSerialNumString": "CAMU", "BackTeleCameraModuleSerialNumString": "CAMT", "FrontCameraModuleSerialNumString": "CAMF",
                      "FrontIRCameraModuleSerialNumString": "CAMI", "FrontIRStructuredLightProjectorSerialNumString": "PROY", "CmClValidationStatus": "Fail" if MALO else "Pass", "FCClValidationStatus": "Pass"},
    "ApplePearlSEPDriver": {"PearlSelfTestResult": 0, "FDRValidated": True},
    "product": {"raw-panel-serial-number": b"\0" * 16 if MALO else b"G9NPANEL+AA+BB\0\0", "coverglass-serial-number": b"GLASS1+X\0"},
}
PANICO = json.dumps({"bug_type": "210"}) + "\n" + json.dumps({"panicString": 'panic(cpu 0 caller 0x0): userspace watchdog timeout: no successful checkins from thermalmonitord\nMissing sensor(s): PRS0 mic1\nmas'})

def leer(s, n):
    b = b""
    while len(b) < n:
        p = s.recv(n - len(b))
        if not p: raise EOFError
        b += p
    return b
def pl_leer(s): return plistlib.loads(leer(s, struct.unpack(">I", leer(s, 4))[0]))
def pl_dar(s, d):
    b = plistlib.dumps(d); s.sendall(struct.pack(">I", len(b)) + b)

def lockdown(s):
    while True:
        q = pl_leer(s); r = q["Request"]; a = {"Request": r}
        if r == "QueryType": a["Type"] = "com.apple.mobile.lockdown"
        elif r == "GetValue":
            d, k = q.get("Domain"), q.get("Key")
            v = (BASE if k is None else BASE.get(k)) if d is None else None if MUDO else DOMINIOS.get((d, k))
            if v is None: a["Error"] = "MissingValue"
            else: a["Value"] = v
        elif r == "StartSession":
            intentos[0] += 1
            if CASO == "empresa": a["Error"] = "MCProtected"
            elif CASO == "confiar" and intentos[0] < 2: a["Error"] = "PasswordProtected"
            else: a.update(SessionID="S", EnableSessionSSL=False)
        elif r == "StartService":
            n = q["Service"]
            if MUDO or (n == "com.apple.afc2" and not MALO) or n not in PUERTOS: a["Error"] = "InvalidService"
            else: a.update(Port=PUERTOS[n], EnableServiceSSL=False)
        elif r in ("StopSession", "Goodbye", "ValidatePair"): pass
        else: a["Error"] = "InvalidService"
        pl_dar(s, a)

def diagnosticos(s):
    while True:
        q = pl_leer(s)
        e = REGISTRO.get(q.get("EntryClass") or q.get("EntryName"))
        pl_dar(s, {"Status": "Success", **({"Diagnostics": {"IORegistry": e}} if e else {})})
def gestion(s):
    while True:
        q = pl_leer(s)["RequestType"]
        if q == "GetCloudConfiguration": pl_dar(s, {"Status": "Acknowledged", "CloudConfiguration": {"IsSupervised": True, "IsMDMUnremovable": True, "OrganizationName": "Empresa Ficticia"} if MALO else {}})
        else: pl_dar(s, {"Status": "Acknowledged", "ProfileMetadata": {"com.x.mdm": {"PayloadDisplayName": "MDM"}} if MALO else {}})
def apps(s):
    pl_leer(s)
    pl_dar(s, {"Status": "BrowsingApplications", "CurrentList": [{"CFBundleIdentifier": "com.privada.app"}] + ([{"CFBundleIdentifier": "com.opa334.TrollStore"}] if MALO else [])})
    pl_dar(s, {"Status": "Complete"})
def mover(s): s.sendall(b"ping")
def afc(s):
    while True:
        magic, total, this, num, op = struct.unpack("<8sQQQQ", leer(s, 40)); body = leer(s, total - 40)
        def dar(op, d=b"", x=b""): s.sendall(struct.pack("<8sQQQQ", b"CFA6LPAA", 40 + len(d) + len(x), 40 + len(d), num, op) + d + x)
        if op == 3:
            path = body.rstrip(b"\0")
            if path == b"/": dar(2, x=b".\0..\0" + (b"panic-full-2026-12-01-101010.0002.ips\0Fotos.ips\0" if MALO else b"JetsamEvent.ips\0"))
            else: dar(1, struct.pack("<Q", 8))
        elif op == 0xD: leido = False; dar(0xE, struct.pack("<Q", 1))
        elif op == 0xF: dar(2, x=b"" if leido else PANICO.encode()); leido = True
        else: dar(1, struct.pack("<Q", 0))

FN = {"com.apple.mobile.diagnostics_relay": diagnosticos, "com.apple.mobile.MCInstall": gestion, "com.apple.mobile.installation_proxy": apps,
      "com.apple.crashreportmover": mover, "com.apple.crashreportcopymobile": afc, "com.apple.afc2": afc}
PUERTOS = {n: 50000 + i for i, n in enumerate(FN)}
POR_PUERTO = {62078: lockdown, **{PUERTOS[n]: f for n, f in FN.items()}}

def mux(s):
    try:
        while True:
            size, ver, typ, tag = struct.unpack("<IIII", leer(s, 16)); q = plistlib.loads(leer(s, size - 16)); m = q["MessageType"]
            def dar(d): b = plistlib.dumps(d); s.sendall(struct.pack("<IIII", 16 + len(b), 1, 8, tag) + b)
            if m == "ListDevices":
                dar({"DeviceList": [{"DeviceID": 1, "MessageType": "Attached", "Properties": {"ConnectionType": "USB", "DeviceID": 1, "LocationID": 1, "ProductID": 0x12A8, "SerialNumber": UDID}}]})
            elif m == "ReadBUID": dar({"BUID": "BUID-PRUEBA"})
            elif m == "ReadPairRecord": dar({"PairRecordData": plistlib.dumps({"HostID": "HOST", "SystemBUID": "BUID-PRUEBA"})})
            elif m == "Connect":
                port = socket.ntohs(q["PortNumber"]); dar({"MessageType": "Result", "Number": 0 if port in POR_PUERTO else 3})
                if port in POR_PUERTO: return POR_PUERTO[port](s)
            else: dar({"MessageType": "Result", "Number": 0})
    except (EOFError, OSError): pass
    finally: s.close()

srv = socket.socket(socket.AF_UNIX); srv.bind(SOCK); srv.listen(32); print("listo", flush=True)
while True: threading.Thread(target=mux, args=(srv.accept()[0],), daemon=True).start()
