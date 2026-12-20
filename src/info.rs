//! `atlbroker info`: what a tool such as cmdatl needs from a spec, as one JSON object.

use crate::diag::json_string as q;
use crate::spec::Spec;

pub fn info(spec: &Spec) -> String {
    let login: Vec<String> = spec
        .login
        .iter()
        .map(|f| {
            let mut out = format!(
                "{{\"name\":{},\"secret\":{},\"optional\":{}",
                q(&f.name),
                f.secret,
                f.optional
            );
            if let Some(d) = &f.default {
                out.push_str(&format!(",\"default\":{}", q(d)));
            }
            if let Some(p) = &f.prompt {
                out.push_str(&format!(",\"prompt\":{}", q(p)));
            }
            out.push('}');
            out
        })
        .collect();
    let options: Vec<String> = spec
        .options
        .iter()
        .map(|o| {
            let mut out = format!(
                "{{\"name\":{},\"type\":{},\"required\":{}",
                q(&o.name),
                q(o.ty.as_str()),
                o.required
            );
            if let Some(d) = &o.default {
                out.push_str(&format!(",\"default\":{d}"));
            }
            if !o.choices.is_empty() {
                let list: Vec<String> = o.choices.iter().map(|c| q(c)).collect();
                out.push_str(&format!(",\"choices\":[{}]", list.join(",")));
            }
            out.push('}');
            out
        })
        .collect();
    let m = &spec.market;
    let list = |items: &mut dyn Iterator<Item = &str>| items.map(q).collect::<Vec<_>>().join(",");
    format!(
        "{{\"atlbroker\":{},\"name\":{},\"environments\":[{}],\"demo_needs_real_market_data\":{},\"count_intervals\":[{}],\"demo_bars\":{},\"login\":[{}],\"options\":[{}],\"market\":{{\"country\":{},\"venue\":{},\"currency\":{},\"open\":{},\"close\":{},\"utc_offset\":{}}},\"intervals\":[{}]}}",
        q(crate::VERSION),
        q(&spec.name),
        list(&mut spec.environments.iter().copied()),
        spec.demo_needs_real_market_data(),
        list(&mut spec.count_intervals().into_iter()),
        spec.demo_bars(),
        login.join(","),
        options.join(","),
        q(&m.country),
        q(&m.venue),
        q(&m.currency),
        q(&m.open),
        q(&m.close),
        q(&m.utc_offset),
        list(&mut m.intervals.iter().map(String::as_str)),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn info_holds_what_cmdatl_reads() {
        let spec = crate::spec::tests::read_text(crate::spec::tests::SAMPLE).unwrap();
        assert_eq!(
            super::info(&spec),
            format!(
                "{{\"atlbroker\":\"{}\",\"name\":\"sample\",\"environments\":[\"real\",\"demo\"],\"demo_needs_real_market_data\":false,\"count_intervals\":[\"1m\",\"1d\"],\"demo_bars\":true,\"login\":[{{\"name\":\"key\",\"secret\":false,\"optional\":false}},{{\"name\":\"secret\",\"secret\":true,\"optional\":false}},{{\"name\":\"account_number\",\"secret\":false,\"optional\":false,\"prompt\":\"Account number: \"}}],\"options\":[{{\"name\":\"account\",\"type\":\"string\",\"required\":true}},{{\"name\":\"limit\",\"type\":\"number\",\"required\":false,\"default\":1.5}},{{\"name\":\"memo\",\"type\":\"string\",\"required\":false}}],\"market\":{{\"country\":\"US\",\"venue\":\"unspecified\",\"currency\":\"USD\",\"open\":\"09:30\",\"close\":\"16:00\",\"utc_offset\":\"-05:00\"}},\"intervals\":[\"1m\",\"1d\"]}}",
                crate::VERSION
            )
        );
    }

    #[test]
    fn a_day_paged_interval_and_a_demo_host_are_seen() {
        use crate::spec::tests::{read_text, sample_with};
        let text = sample_with(
            "response.data.rows = { day = \"date YYYYMMDD\", hm = \"time HHmm\", o = \"open\", h = \"high\", l = \"low\", c = \"close\", v = \"volume\" }\n",
            "response.data.rows = { day = \"date YYYYMMDD\", hm = \"time HHmm\", o = \"open\", h = \"high\", l = \"low\", c = \"close\", v = \"volume\" }\n\n[bars.\"1m\"]\npaging = \"day\"\n\n[bars.demo]\nhost = \"rest\"\n\n[paging.day]\nbefore = \"oldest - 1s same day\"\nalways = true\nmax_pages = 5\nends = \"partial\"\n",
        );
        let spec = read_text(&text).unwrap();
        assert_eq!(spec.count_intervals(), ["1d"]);
        assert!(!spec.demo_bars());
        // Each environment lands on the same URL, through hosts whose own URLs differ.
        let swapped = sample_with(
            "data = \"https://data.sample.test\"\n",
            "data = { real = \"https://data.sample.test\", demo = \"https://other.sample.test\" }\npaperdata = { real = \"https://other.sample.test\", demo = \"https://data.sample.test\" }\n",
        ) + "\n[bars.demo]\nhost = \"paperdata\"\n";
        assert!(!read_text(&swapped).unwrap().demo_bars());
    }
}
