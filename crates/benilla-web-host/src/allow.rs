//! Site, ze kterych smi prijit klient. Server stranky vydava data hry, takze nesmi byt verejny:
//! spojeni z adresy mimo seznam se zavre hned po prijeti, jeste pred TLS a pred jakymkoli dotazem.
//! Vyjimka je `--public` ([`Allow::everyone`]): seznam se vypne a data chrani jen prihlaseni
//! hernim uctem; o tom rozhoduje ten, kdo server provozuje.
//!
//! Vychozi seznam jsou adresy tohoto pocitace, domaci site a Radmin VPN ([`PRIVATE`]). Seznam z
//! `--allow` ho nahrazuje (tento pocitac zustava vzdy) a smi obsahovat jen site uvnitr
//! [`PRIVATE`], nebo jednotlive adresy; sirsi verejny rozsah se odmitne.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Rozsahy, ktere nejsou verejny internet: tento pocitac, domaci site, linkove adresy, sdilene
/// adresy poskytovatelu (pouziva je Tailscale) a 26.0.0.0/8, kde bezi Radmin VPN.
const PRIVATE: [&str; 10] = [
    "127.0.0.0/8",
    "::1/128",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
    "100.64.0.0/10",
    "26.0.0.0/8",
    "fc00::/7",
    "fe80::/10",
];

/// Tento pocitac; povoleny vzdy, i kdyz ho `--allow` neuvadi.
const LOOPBACK: [&str; 2] = ["127.0.0.0/8", "::1/128"];

/// Jedna sit: adresa s vynulovanou casti pocitace a delka predpony.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Net {
    addr: IpAddr,
    prefix: u8,
}

fn mask4(ip: Ipv4Addr, prefix: u8) -> Ipv4Addr {
    let bits = u32::from(ip);
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - u32::from(prefix))
    };
    Ipv4Addr::from(bits & mask)
}

fn mask6(ip: Ipv6Addr, prefix: u8) -> Ipv6Addr {
    let bits = u128::from(ip);
    let mask = if prefix == 0 {
        0
    } else {
        u128::MAX << (128 - u32::from(prefix))
    };
    Ipv6Addr::from(bits & mask)
}

impl Net {
    /// `192.168.1.0/24`, `26.1.2.3` (jedna adresa), `fd00::/8`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (addr, prefix) = match text.split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix)),
            None => (text, None),
        };
        let addr: IpAddr = addr
            .parse()
            .map_err(|_| format!("`{text}` neni adresa ani sit (napr. 192.168.1.0/24)"))?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) => p
                .parse::<u8>()
                .ok()
                .filter(|p| *p <= max)
                .ok_or_else(|| format!("`{text}`: delka site musi byt 0 az {max}"))?,
            None => max,
        };
        let addr = match addr {
            IpAddr::V4(ip) => IpAddr::V4(mask4(ip, prefix)),
            IpAddr::V6(ip) => IpAddr::V6(mask6(ip, prefix)),
        };
        Ok(Self { addr, prefix })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => mask4(ip, self.prefix) == net,
            (IpAddr::V6(net), IpAddr::V6(ip)) => mask6(ip, self.prefix) == net,
            _ => false,
        }
    }

    /// Cela sit lezi uvnitr `outer`.
    fn within(&self, outer: &Net) -> bool {
        self.prefix >= outer.prefix && outer.contains(self.addr)
    }

    fn is_single(&self) -> bool {
        self.prefix == if self.addr.is_ipv4() { 32 } else { 128 }
    }
}

impl std::fmt::Display for Net {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_single() {
            write!(f, "{}", self.addr)
        } else {
            write!(f, "{}/{}", self.addr, self.prefix)
        }
    }
}

fn nets(list: &[&str]) -> Vec<Net> {
    list.iter()
        .map(|n| Net::parse(n).expect("pevny seznam siti je platny"))
        .collect()
}

/// Adresa, jak ji vidi seznam: IPv4 zabalena v IPv6 (`::ffff:a.b.c.d`) je IPv4.
pub fn canonical(ip: IpAddr) -> IpAddr {
    ip.to_canonical()
}

/// Lezi adresa v rozsazich, ktere nejsou verejny internet?
pub fn is_private(ip: IpAddr) -> bool {
    let ip = canonical(ip);
    nets(&PRIVATE).iter().any(|n| n.contains(ip))
}

/// Seznam povolenych siti.
#[derive(Clone, Debug)]
pub struct Allow {
    nets: Vec<Net>,
}

impl Allow {
    /// Vychozi seznam: vsechno z [`PRIVATE`].
    pub fn private() -> Self {
        Self {
            nets: nets(&PRIVATE),
        }
    }

    /// Seznam z `--allow`. Prazdny znamena vychozi. Kazda polozka musi lezet uvnitr [`PRIVATE`],
    /// nebo to musi byt jedna adresa (kamarad s verejnou adresou); cokoli sirsiho by server
    /// otevrelo verejne a odmitne se.
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        if args.is_empty() {
            return Ok(Self::private());
        }
        let private = nets(&PRIVATE);
        let mut list = nets(&LOOPBACK);
        for arg in args {
            let net = Net::parse(arg)?;
            if !net.is_single() && !private.iter().any(|p| net.within(p)) {
                return Err(format!(
                    "`{arg}` je verejny rozsah adres. Server stranky vydava data hry a nesmi byt \
                     verejny: povol domaci sit, Radmin (26.0.0.0/8), nebo jednotlive adresy kamaradu."
                ));
            }
            if !list.contains(&net) {
                list.push(net);
            }
        }
        Ok(Self { nets: list })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = canonical(ip);
        self.nets.iter().any(|n| n.contains(ip))
    }

    /// Kdokoli odkudkoli (`--public`). Data hry pak chrani jen prihlaseni hernim uctem.
    pub fn everyone() -> Self {
        Self {
            nets: nets(&["0.0.0.0/0", "::/0"]),
        }
    }

    /// Seznam, ktery nepusti nikoho; jen pro zkousky odmitnuti.
    #[cfg(test)]
    pub fn nobody() -> Self {
        Self { nets: Vec::new() }
    }
}

impl std::fmt::Display for Allow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<String> = self.nets.iter().map(Net::to_string).collect();
        f.write_str(&parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn a_net_holds_its_addresses_and_nothing_else() {
        let net = Net::parse("192.168.1.77/24").unwrap();
        assert_eq!(net.to_string(), "192.168.1.0/24");
        assert!(net.contains(ip("192.168.1.1")));
        assert!(net.contains(ip("192.168.1.255")));
        assert!(!net.contains(ip("192.168.2.1")));
        assert!(!net.contains(ip("::1")));
        let all = Net::parse("0.0.0.0/0").unwrap();
        assert!(all.contains(ip("8.8.8.8")));
        let one = Net::parse("26.1.2.3").unwrap();
        assert!(one.contains(ip("26.1.2.3")));
        assert!(!one.contains(ip("26.1.2.4")));
        assert_eq!(one.to_string(), "26.1.2.3");
        let v6 = Net::parse("fd00::/8").unwrap();
        assert!(v6.contains(ip("fd12:3456:789a:8::1")));
        assert!(!v6.contains(ip("2001:db8::1")));
    }

    #[test]
    fn malformed_nets_are_refused() {
        for bad in [
            "",
            "abc",
            "192.168.1.0/33",
            "::1/129",
            "192.168.1.0/x",
            "1.2.3/8",
        ] {
            assert!(Net::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_default_list_is_home_networks_and_radmin_only() {
        let allow = Allow::private();
        for inside in [
            "127.0.0.1",
            "::1",
            "192.168.1.20",
            "10.1.2.3",
            "172.31.255.1",
            "26.9.8.7",
            "100.100.1.1",
            "fd12:3456:789a:8::1",
            "::ffff:192.168.1.20",
        ] {
            assert!(allow.contains(ip(inside)), "{inside}");
        }
        for outside in [
            "8.8.8.8",
            "172.32.0.1",
            "25.1.2.3",
            "27.0.0.1",
            "2001:db8:1::1",
            "::ffff:8.8.8.8",
        ] {
            assert!(!allow.contains(ip(outside)), "{outside}");
        }
    }

    #[test]
    fn a_custom_list_replaces_the_default_but_keeps_this_computer() {
        let allow = Allow::from_args(&["26.1.0.0/16".into(), "203.0.113.7".into()]).unwrap();
        assert!(allow.contains(ip("127.0.0.1")));
        assert!(allow.contains(ip("26.1.9.9")));
        assert!(allow.contains(ip("203.0.113.7")));
        assert!(!allow.contains(ip("26.32.0.1")));
        assert!(!allow.contains(ip("192.168.1.20")));
        assert!(!allow.contains(ip("203.0.113.8")));
    }

    #[test]
    fn a_public_range_is_refused() {
        for public in [
            "0.0.0.0/0",
            "::/0",
            "203.0.113.0/24",
            "26.0.0.0/7",
            "192.0.0.0/8",
        ] {
            assert!(Allow::from_args(&[public.into()]).is_err(), "{public}");
        }
        assert!(Allow::from_args(&["10.0.0.0/8".into()]).is_ok());
        assert!(Allow::from_args(&["192.168.1.0/24".into()]).is_ok());
    }

    #[test]
    fn everyone_is_everyone() {
        let allow = Allow::everyone();
        for any in ["127.0.0.1", "192.168.1.20", "203.0.113.8", "2001:db8::1", "::1"] {
            assert!(allow.contains(ip(any)), "{any}");
        }
    }

    #[test]
    fn private_means_not_the_public_internet() {
        assert!(is_private(ip("192.168.1.20")));
        assert!(is_private(ip("26.1.2.3")));
        assert!(!is_private(ip("2001:db8:1:2::1")));
        assert!(!is_private(ip("2001:0:14c9:d804::1")));
    }
}
