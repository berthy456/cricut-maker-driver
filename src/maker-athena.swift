import Foundation
import IOBluetooth
import CommonCrypto

// maker-athena [--addr A] [--channel 5] [--seconds N] [--send-file F] [--gap ms]
//              [--kek HEX] [--session-key HEX] [--no-handshake] [--plain-file F]
//
// Speaks the Athena wire protocol directly over RFCOMM:
//   handshake  e5, cf, 0a, c7(48 random)
//   key        AES-256-ECB decrypt the c7 reply with --kek -> [offset][32-byte session key]
//   frames     AES-256-ECB encrypt [u16 BE len][opcode args][zero pad][checksum],
//              send as [u16 0x8000|blockLen][ciphertext]
// Replies are logged raw and, when they are 0x8000|n, decrypted.

func opt(_ name: String, _ def: String) -> String {
    let a = CommandLine.arguments
    if let i = a.firstIndex(of: name), i + 1 < a.count { return a[i + 1] }
    return def
}

let ADDR = opt("--addr", ProcessInfo.processInfo.environment["CRICUT_MAKER_ADDR"] ?? "")
let CHANNEL = BluetoothRFCOMMChannelID(Int(opt("--channel", "5")) ?? 5)
let SECONDS = Int(opt("--seconds", "45")) ?? 45
let SENDFILE = opt("--send-file", "/tmp/athena-send.txt")
let GAP = Int(opt("--gap", "120")) ?? 120
let KEK = opt("--kek", "184086c9cbb2e51e002c878a8b0538d9aa603694dbc3dd83551621e2ad37cd4c")
let SESSION0 = opt("--session-key", "")
let GOTIMEOUT = Int(opt("--go-timeout", "120")) ?? 120
let NO_HANDSHAKE = CommandLine.arguments.contains("--no-handshake")
let LOGPATH = ProcessInfo.processInfo.environment["ATHENA_LOG"] ?? "/tmp/athena.log"

let CLOCK = DateFormatter()
CLOCK.dateFormat = "HH:mm:ss"
func say(_ s: String) {
    let line = CLOCK.string(from: Date()) + "  " + s
    print(line); fflush(stdout)
    if let h = FileHandle(forWritingAtPath: LOGPATH) {
        h.seekToEndOfFile(); h.write((line + "\n").data(using: .utf8)!); h.closeFile()
    } else {
        try? (line + "\n").write(toFile: LOGPATH, atomically: true, encoding: .utf8)
    }
}
func hx(_ b: [UInt8], _ sep: String = " ") -> String { b.map { String(format: "%02x", $0) }.joined(separator: sep) }
func unhex(_ s: String) -> [UInt8] {
    let raw = s.replacingOccurrences(of: " ", with: "").replacingOccurrences(of: ":", with: "")
    var out: [UInt8] = []
    var it = raw.startIndex
    while it < raw.endIndex {
        guard let j = raw.index(it, offsetBy: 2, limitedBy: raw.endIndex),
              let v = UInt8(raw[it..<j], radix: 16) else { return [] }
        out.append(v); it = j
    }
    return out
}

func aes(_ key: [UInt8], _ data: [UInt8], encrypt: Bool) -> [UInt8] {
    var out = [UInt8](repeating: 0, count: data.count + kCCBlockSizeAES128)
    var written = 0
    let st = CCCrypt(encrypt ? CCOperation(kCCEncrypt) : CCOperation(kCCDecrypt),
                     CCAlgorithm(kCCAlgorithmAES), CCOptions(kCCOptionECBMode),
                     key, key.count, nil,
                     data, data.count,
                     &out, out.count, &written)
    guard st == kCCSuccess else { say("cccrypt=\(st)"); return [] }
    return Array(out.prefix(written))
}

// [u16 BE len][body][zero padding][checksum], total a multiple of 16.
func block(_ body: [UInt8]) -> [UInt8] {
    let total = ((2 + body.count + 1 + 15) / 16) * 16
    var b = [UInt8](repeating: 0, count: total)
    b[0] = UInt8((body.count >> 8) & 0xff)
    b[1] = UInt8(body.count & 0xff)
    for (i, v) in body.enumerated() { b[2 + i] = v }
    var sum = b[0] &+ b[1]
    for v in body { sum = sum &+ v }
    b[total - 1] = sum
    return b
}
// Plaintext frames are raw [u16 BE len][body] -- no padding, no checksum.
// Only the encrypted block is padded and checksummed.
func frame(_ body: [UInt8], _ key: [UInt8]?) -> [UInt8] {
    guard let key = key else {
        return [UInt8((body.count >> 8) & 0xff), UInt8(body.count & 0xff)] + body
    }
    let blk = block(body)
    let ct = aes(key, blk, encrypt: true)
    let hdr = 0x8000 | blk.count
    return [UInt8((hdr >> 8) & 0xff), UInt8(hdr & 0xff)] + ct
}

final class Link: NSObject, IOBluetoothRFCOMMChannelDelegate {
    var closed = false
    var rx: [UInt8] = []
    var sessionKey: [UInt8]?
    var keyFrom = ""
    var awaitingKeyReply = false
    var lights: UInt8 = 0
    var buttons: UInt8 = 0
    var progress: UInt8 = 0
    var dial: UInt8 = 0
    var haveInterface = false
    var sawStatus = false

    func rfcommChannelOpenComplete(_ rfcommChannel: IOBluetoothRFCOMMChannel!, status error: IOReturn) {
        say("openComplete status=\(String(format: "0x%08x", error))")
    }
    func rfcommChannelData(_ rfcommChannel: IOBluetoothRFCOMMChannel!, data dataPointer: UnsafeMutableRawPointer!, length dataLength: Int) {
        let d = Array(UnsafeBufferPointer(start: dataPointer.assumingMemoryBound(to: UInt8.self), count: dataLength))
        rx.append(contentsOf: d)
        say("RX \(dataLength)B  \(hx(d))")
        drain()
    }
    func rfcommChannelClosed(_ rfcommChannel: IOBluetoothRFCOMMChannel!) { say("channelClosed"); closed = true }
    func rfcommChannelFlowControlChanged(_ rfcommChannel: IOBluetoothRFCOMMChannel!) {
        say("flowControlChanged paused=\(rfcommChannel?.isTransmissionPaused() ?? false)")
    }
    func rfcommChannelWriteComplete(_ rfcommChannel: IOBluetoothRFCOMMChannel!, refcon: UnsafeMutableRawPointer!, status error: IOReturn) {
        if error != 0 { say("writeComplete status=\(String(format: "0x%08x", error))") }
    }

    // Replies are framed [u16 BIG-endian len][body]; encrypted replies carry bit 15.
    func drain() {
        while rx.count >= 2 {
            let raw = Int(rx[0]) << 8 | Int(rx[1])
            let enc = (raw & 0x8000) != 0
            let n = raw & 0x7fff
            if n == 0 || n > 1024 { rx.removeFirst(); continue }
            if rx.count < 2 + n { break }
            let body = Array(rx[2 ..< 2 + n])
            rx.removeFirst(2 + n)
            report(body, enc)
        }
    }

    func report(_ body: [UInt8], _ enc: Bool) {
        // The c7 reply arrives both framed (0x8000|48) and unframed; both carry the same
        // 48 bytes of KEK ciphertext.
        if awaitingKeyReply && sessionKey == nil && body.count >= 48 { deriveKey(body); if sessionKey != nil { return } }
        if !enc { say("  ACK " + hx(body)); decode(body); return }
        guard let key = sessionKey, body.count >= 16, body.count % 16 == 0 else {
            return
        }
        let pt = aes(key, body, encrypt: false)
        guard !pt.isEmpty else { return }
        // The inner length in a reply block is LITTLE-endian (requests are big-endian).
        let len = Int(pt[1]) << 8 | Int(pt[0])
        guard len >= 1, pt.count >= 2 + len else { say("  DEC len=\(len) full=\(hx(pt))"); return }
        let body = Array(pt[2 ..< 2 + len])
        say("  DEC len=\(len) body=\(hx(body))  full=\(hx(pt))")
        decode(body)
    }

    // 73 InterfaceState: [73][lights][buttons][03][progress][dial]
    // 60 MachineStatus, b9 ReadPosition (two big-endian f32, machine inches).
    func decode(_ b: [UInt8]) {
        switch b[0] {
        case 0x73 where b.count >= 6:
            // Explore Air 2 layout is [73][lights][buttons][03][progress][dial]. On the Maker
            // byte 2 is pinned at 0f and byte 3 is the one that moves, so print all of them.
            lights = b[1]; buttons = b[3]; progress = b[4]; dial = b[5]
            haveInterface = true
            var f = ""
            if lights & 0x20 != 0 { f += "LOAD " }
            if lights & 0x10 != 0 { f += "MAT " }
            if lights & 0x08 != 0 { f += "GOBLINK " }
            if lights & 0x04 != 0 { f += "GOSOLID " }
            if buttons & 0x04 != 0 { f += "btn:LOAD " }
            if buttons & 0x02 != 0 { f += "btn:GO " }
            say("  IFACE " + hx(Array(b.prefix(6))) + "  lights=\(String(format: "%02x", lights)) b2=\(String(format: "%02x", b[2])) b3=\(String(format: "%02x", b[3])) b4=\(String(format: "%02x", b[4])) b5=\(String(format: "%02x", b[5]))  \(f)")
        case 0x60 where b.count >= 3:
            sawStatus = true
            say("  STATUS " + hx(Array(b.prefix(4))))
        case 0xb9 where b.count >= 9:
            let x = UInt32(b[1]) << 24 | UInt32(b[2]) << 16 | UInt32(b[3]) << 8 | UInt32(b[4])
            let y = UInt32(b[5]) << 24 | UInt32(b[6]) << 16 | UInt32(b[7]) << 8 | UInt32(b[8])
            say(String(format: "  POS x=%.3f y=%.3f", Double(Float(bitPattern: x)), Double(Float(bitPattern: y))))
        default:
            break
        }
    }

    // The c7 reply is 48 bytes of ciphertext: [1-byte offset][32-byte session key][tail].
    // The c7 reply is 48 bytes of KEK ciphertext: [1-byte offset][32-byte session key][tail].
    // Some firmwares prefix it with a 2-byte inner length.
    func deriveKey(_ body: [UInt8]) {
        let kek = unhex(KEK)
        for skip in [0, 2] {
            guard body.count >= skip + 48 else { continue }
            let pt = aes(kek, Array(body[skip ..< skip + 48]), encrypt: false)
            say("KEYBLOCK skip=\(skip): " + hx(pt))
            guard pt.count >= 32 else { continue }
            let off = Int(pt[0])
            guard off >= 1, off + 32 <= pt.count else { say("  bad key offset \(off)"); continue }
            sessionKey = Array(pt[off ..< off + 32])
            keyFrom = "kek"
            awaitingKeyReply = false
            say("SESSION KEY (skip \(skip), offset \(off)) \(hx(sessionKey!, ""))")
            return
        }
    }
}

guard !ADDR.isEmpty else { say("no address: pass --addr AA:BB:CC:DD:EE:FF or set CRICUT_MAKER_ADDR"); exit(1) }
say("== maker-athena addr=\(ADDR) channel=\(CHANNEL) ==")
guard let dev = IOBluetoothDevice(addressString: ADDR) else { say("no such device"); exit(1) }
say("target name=\(dev.name ?? "?") paired=\(dev.isPaired()) connected=\(dev.isConnected())")
if !dev.isConnected() { say("openConnection=\(String(format: "0x%08x", dev.openConnection()))") }

let link = Link()
if !SESSION0.isEmpty { link.sessionKey = unhex(SESSION0); link.keyFrom = "cli" }

var ch: IOBluetoothRFCOMMChannel? = nil
let e = dev.openRFCOMMChannelSync(&ch, withChannelID: CHANNEL, delegate: link)
guard e == 0, let ch = ch else { say("openRFCOMM ch\(CHANNEL)=\(String(format: "0x%08x", e))"); exit(2) }
say("OPEN ch=\(ch.getID()) mtu=\(ch.getMTU())")

func sendFrame(_ label: String, _ body: [UInt8], _ forcePlain: Bool) {
    let key = forcePlain ? nil : link.sessionKey
    let f = frame(body, key)
    var bytes = f
    let st = ch.writeSync(&bytes, length: UInt16(bytes.count))
    say("TX \(key != nil ? "enc " : "plain ")\(label) body=\(hx(body)) wire=\(hx(f)) writeSync=\(String(format: "0x%08x", st))")
}
func send(_ label: String, _ body: [UInt8]) { sendFrame(label, body, false) }

let rnd = { (n: Int) in (0..<n).map { _ in UInt8.random(in: 0...255) } }
let run = RunLoop.main
func wait(_ s: Double) { run.run(until: Date().addingTimeInterval(s)) }

if !NO_HANDSHAKE {
    let pre = [UInt8](repeating: 0, count: 61)
    send("PreHandshake(e5)", [0xe5] + pre)
    wait(0.6)
    send("SeedRandom(cf)", [0xcf] + rnd(3))
    wait(0.6)
    send("ClearErrors(0a)", [0x0a])
    wait(0.6)
    // The machine sometimes answers c7 with a block that is not KEK-decryptable.
    // Re-seeding and asking again recovers it.
    // A derived key is only good if the machine then answers an encrypted poll.
    func verifyKey() -> Bool {
        link.sawStatus = false
        send("Verify(60)", [0x60, 0, 0, 0])
        let until = Date().addingTimeInterval(2.5)
        while Date() < until && !link.sawStatus { wait(0.2) }
        return link.sawStatus
    }

    for attempt in 1...8 {
        link.awaitingKeyReply = true
        send("SeedRandom(cf)#\(attempt)", [0xcf] + rnd(3))
        wait(0.8)
        send("NewAES(c7)#\(attempt)", [0xc7] + rnd(48))
        let until = Date().addingTimeInterval(5)
        while Date() < until && link.sessionKey == nil { wait(0.2) }
        if link.sessionKey != nil {
            if verifyKey() { break }
            say("key \(attempt) did not decrypt a reply, retrying")
            link.sessionKey = nil
            link.keyFrom = ""
        }
        wait(0.8)
    }
    if link.sessionKey == nil { say("no session key recovered"); exit(3) }
}

guard let txt = try? String(contentsOfFile: SENDFILE, encoding: .utf8) else { say("no \(SENDFILE)"); exit(4) }
let lines = txt.split(separator: "\n").map { String($0).trimmingCharacters(in: .whitespaces) }
    .filter { !$0.isEmpty && !$0.hasPrefix("#") }
func iface() { sendFrame("Interface(73)", [0x73], false); wait(0.35) }

func waitButton(_ mask: UInt8, _ what: String) -> Bool {
    link.buttons = 0
    let deadline = Date().addingTimeInterval(Double(GOTIMEOUT))
    while Date() < deadline {
        iface()
        if link.haveInterface, link.buttons & mask != 0 {
            say("-- \(what) pressed (buttons=\(String(format: "%02x", link.buttons)))")
            return true
        }
    }
    say("-- no \(what) press within \(GOTIMEOUT)s")
    return false
}

func clearButtons() { say("-- clear buttons"); sendFrame("ClearButtons(71)", [0x71, 0x0f], false); wait(0.4) }
func lights(_ a: UInt8, _ b: UInt8) {
    sendFrame("Lights(72)", [0x72, a, b], false); wait(0.4)
}

// The verified Design Space Go sequence: clear, blink Go, wait for the press, clear, Go solid.
func goSequence() {
    clearButtons()
    lights(0x02, 0x08)
    _ = waitButton(0x02, "GO")
    clearButtons()
    lights(0x02, 0x04)
}

say("sending \(lines.count) frames")
for line in lines {
    // '@' is a directive, '!' sends the frame unencrypted, '#' is a comment.
    if line.hasPrefix("@") {
        let parts = line.dropFirst().split(separator: " ").map(String.init)
        switch parts.first ?? "" {
        case "go": goSequence()
        case "any": clearButtons(); _ = waitButton(0xff, "button")
        case "clear": clearButtons()
        case "lights":
            if parts.count >= 3, let a = UInt8(parts[1], radix: 16), let b = UInt8(parts[2], radix: 16) {
                lights(a, b)
            } else { say("bad directive: \(line)") }
        default: say("bad directive: \(line)")
        }
        continue
    }
    let plain = line.hasPrefix("!")
    let body = unhex(plain ? String(line.dropFirst()) : line)
    if body.isEmpty { say("bad hex: \(line)"); continue }
    sendFrame("0x" + String(format: "%02x", body[0]), body, plain)
    if GAP > 0 { wait(Double(GAP) / 1000.0) }
}

wait(3.0)
say("total RX bytes \(link.rx.count)")
_ = ch.close()
say("done")
