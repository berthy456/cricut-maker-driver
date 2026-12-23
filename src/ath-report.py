import re, sys

TAGS = ("IFACE", "STATUS", "POS ", "-- ", "SESSION KEY", "KEYBLOCK", "total RX", "no session key")
TX = re.compile(r"TX (enc|plain) (0x[0-9a-f]+) body=((?:[0-9a-f]{2} )+[0-9a-f]{2})")
DEC = re.compile(r"DEC len=\d+ body=((?:[0-9a-f]{2} )+[0-9a-f]{2})")
ACK = re.compile(r"ACK ((?:[0-9a-f]{2} )+[0-9a-f]{2})")

for l in sys.stdin:
    l = l.rstrip()
    m = re.match(r"(\d{2}:\d{2}:\d{2}) ", l)
    t = m.group(1) if m else "        -"
    for tag in TAGS:
        i = l.find(tag)
        if i >= 0:
            print("%s  %s" % (t, l[i:].strip()))
            break
    else:
        m = TX.search(l)
        if m:
            print("%s  TX[%s] %s" % (t, m.group(1)[0], m.group(3).strip()))
            continue
        m = DEC.search(l)
        if m:
            print("%s  RX  %s" % (t, m.group(1).strip()))
            continue
        m = ACK.search(l)
        if m:
            print("%s  ACK %s" % (t, m.group(1).strip()))
