//! LISTENING PORTS a source text STATES (2026-12-16; EDITED, not compiled): the producer-side provenance for the service-port <-> code cross-modal link. A port is read only where the code states it: an integer
//! literal 1..65535 inside the argument list of a call named `listen`, `bind`, `serve`, `listen_and_serve`, `run` is NOT included (too generic), or as the value of a name that is exactly `port` / `PORT`
//! (`port = 8080`, `PORT: 8080`, `const PORT = 3000`). Nothing is inferred from a framework default (an unstated port is absent), and a number outside 1..65535 is not a port.
//! A text that merely CONTAINS digits elsewhere is not read.
pub struct StatedPort { pub port: u16, pub line: usize, pub basis: &'static str }

fn ints_in(s: &str) -> Vec<u32> {
    // whole digit runs only; a run touching a '.' is part of an address or a decimal (127.0.0.1, 1.5), never a port
    let c: Vec<char> = s.chars().collect(); let mut out = Vec::new(); let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() { let st = i; while i < c.len() && c[i].is_ascii_digit() { i += 1; }
            let (before_dot, after_dot) = (st > 0 && c[st - 1] == '.', i < c.len() && c[i] == '.');
            if !before_dot && !after_dot { if let Ok(n) = c[st..i].iter().collect::<String>().parse::<u32>() { out.push(n); } }
        } else { i += 1; }
    }
    out
}

pub fn listening_ports(code: &str) -> Vec<StatedPort> {
    let mut out: Vec<StatedPort> = Vec::new();
    for (ln, line) in code.lines().enumerate() {
        let l = line.trim_start();
        if l.starts_with('#') || l.starts_with("//") { continue; }   // a commented-out line states nothing
        for name in ["listen_and_serve(", "listen(", "bind(", "serve("] {
            let mut from = 0;
            while let Some(i) = line[from..].find(name) {
                let start = from + i;
                let before_ok = start == 0 || !line[..start].chars().last().map_or(false, |c| c.is_alphanumeric() || c == '_') || line[..start].ends_with('.');   // `.listen(` yes, `my_listen(` no
                let args = &line[start + name.len()..];
                let args = args.split(')').next().unwrap_or(args).to_string();
                if before_ok { for n in ints_in(&args) { if (1..=65535).contains(&n) { out.push(StatedPort { port: n as u16, line: ln + 1, basis: "integer literal in a listen / bind / serve call" }); } } }
                from = start + name.len();
            }
        }
        // `port` / `PORT` as a whole identifier followed by = or :
        let lower = line.to_string();
        for key in ["port", "PORT", "Port"] {
            let mut from = 0;
            while let Some(i) = lower[from..].find(key) {
                let s = from + i; let e = s + key.len();
                let left_ok = s == 0 || !lower[..s].chars().last().map_or(false, |c| c.is_alphanumeric() || c == '_');
                let right = lower[e..].trim_start();
                if left_ok && (right.starts_with('=') && !right.starts_with("==") || right.starts_with(':')) {
                    let rhs = right[1..].trim_start();
                    let digits: String = rhs.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(n) = digits.parse::<u32>() { if (1..=65535).contains(&n) { out.push(StatedPort { port: n as u16, line: ln + 1, basis: "a name `port` assigned an integer literal" }); } }
                }
                from = e;
            }
        }
    }
    out.sort_by_key(|p| (p.line, p.port)); out.dedup_by_key(|p| (p.line, p.port));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ports(c: &str) -> Vec<u16> { listening_ports(c).iter().map(|p| p.port).collect() }
    #[test] fn a_listen_call_states_its_port() { assert_eq!(ports("app.listen(3000)"), vec![3000]); assert_eq!(ports("server.listen(8080, '0.0.0.0')"), vec![8080]); }
    #[test] fn a_bind_tuple_states_its_port() { assert_eq!(ports("sock.bind((\"0.0.0.0\", 8080))"), vec![8080]); }
    #[test] fn a_port_constant_states_its_port() { assert_eq!(ports("PORT = 5000"), vec![5000]); assert_eq!(ports("const PORT = 3000;"), vec![3000]); assert_eq!(ports("port: 9000,"), vec![9000]); }
    #[test] fn digits_elsewhere_are_not_a_port() { assert!(ports("x = 9999").is_empty()); assert!(ports("total_port_count = 12").is_empty()); assert!(ports("if port == 80 { }").is_empty()); }
    #[test] fn an_out_of_range_number_and_a_comment_state_nothing() { assert!(ports("app.listen(70000)").is_empty()); assert!(ports("# app.listen(3000)").is_empty()); assert!(ports("// PORT = 80").is_empty()); }
    #[test] fn the_digits_of_an_ip_address_are_not_ports() { assert_eq!(ports("sock.bind((\"127.0.0.1\", 8080))"), vec![8080]); assert!(ports("srv.listen(\"10.0.0.5\")").is_empty()); }
    #[test] fn a_longer_name_that_ends_in_listen_is_not_the_call() { assert!(ports("my_listen(3000)").is_empty()); }
    #[test] fn two_ports_on_two_lines_are_both_read_in_order() { assert_eq!(ports("a.listen(80)\nb.bind(('', 443))"), vec![80, 443]); }
}
