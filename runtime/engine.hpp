// The engine: the same text in every generated header, inside the broker's namespace; private, not an API.

namespace atl = algotradelib;

namespace engine {

namespace json = boost::json;
namespace http = boost::beast::http;

/** @brief The clock replies are stamped with. */
using Clock = std::function<std::chrono::system_clock::time_point()>;

/** @brief A request as a transport sends it. */
struct Request {
  /** @brief The scheme and host, such as `https://api.example.com`. */
  std::string origin_;
  http::verb method_{http::verb::get};
  std::string target_;
  std::string body_;
  std::vector<std::pair<std::string, std::string>> headers_;
};

/** @brief Sends a request once and returns its reply; throws when none arrives. It never sends a request again. */
using Transport = std::function<atl::network::HttpResponse(const Request&)>;

/** @brief A value a template sends. */
enum class Name {
  SYMBOL,
  SIDE,
  QUANTITY,
  PRICE,
  ORDER_TYPE,
  TIME_IN_FORCE,
  VENUE,
  INTERVAL,
  COUNT,
  BEFORE,
  ADJUSTED,
  CURRENCY,
  FROM,
  TO,
  ORDER_ID,
  BRANCH,
  TOKEN,
  NOW,
  CONFIRM_HIGH_VALUE,
  LOGIN,
  OPTION,
};

/** @brief What a placeholder sends when its value is absent. */
enum class Absent {
  REQUIRED,
  OMIT,
  OR,
  NOW,
  TODAY,
};

/** @brief A date sent as the instant it begins, or begins plus 24 hours; a count as the bars still wanted. */
enum class Edge {
  NONE,
  START,
  END,
  LEFT,
};

/** @brief How a date or a time is written. */
enum class Format {
  NONE,
  PATTERN,
  RFC3339,
  EPOCH_S,
  EPOCH_MS,
  /** @brief A listed order's quantity: the filled quantity where the field is absent. */
  OR_FILLED,
  UNLESS_ZERO,
  /** @brief A percentage read as a ratio. */
  PERCENT,
  /** @brief Absent where the row's field, before `=` in the pattern, is the text after it, or with `WHEN_FIELD` is not. */
  UNLESS_FIELD,
  WHEN_FIELD,
  ADD,
  STRIP,
};

/** @brief Literal text, or a placeholder. */
struct Piece {
  bool value_{false};
  std::string text_;
  Name name_{Name::SYMBOL};
  std::string arg_;
  Absent absent_{Absent::REQUIRED};
  std::string otherwise_;
  Format format_{Format::NONE};
  std::string pattern_;
  /** @brief Added to the value: milliseconds for a time, a number for a count. */
  long long offset_{0};
  /** @brief A count's most, or 0. */
  long long cap_{0};
  Edge edge_{Edge::NONE};
};

using Template = std::vector<Piece>;

inline Piece text(std::string literal) {
  Piece piece;
  piece.text_ = std::move(literal);
  return piece;
}

/** @brief A placeholder; `arg` names a login field or an option. */
inline Piece value(
  Name name, Absent absent = Absent::REQUIRED, std::string otherwise = {}, std::string arg = {},
  Format format = Format::NONE, std::string pattern = {}, long long offset = 0, long long cap = 0,
  Edge edge = Edge::NONE
) {
  Piece piece;
  piece.value_ = true;
  piece.name_ = name;
  piece.absent_ = absent;
  piece.otherwise_ = std::move(otherwise);
  piece.arg_ = std::move(arg);
  piece.format_ = format;
  piece.pattern_ = std::move(pattern);
  piece.offset_ = offset;
  piece.cap_ = cap;
  piece.edge_ = edge;
  return piece;
}

/** @brief A value for an environment, a side and an order type; empty means every one. */
template <class T>
struct Case {
  std::string env_;
  std::string side_;
  T value_;
  std::string type_;
};

template <class T>
using Varied = std::vector<Case<T>>;

/** @brief The case for an environment, a side and an order type, or null. */
template <class T>
const Case<T>* picked(const Varied<T>& cases, std::string_view env, std::string_view side, std::string_view type = {}) {
  for (const auto& one : cases) {
    if (
      (one.env_.empty() || one.env_ == env) && (one.side_.empty() || one.side_ == side) &&
      (one.type_.empty() || one.type_ == type)
    ) {
      return &one;
    }
  }
  return nullptr;
}

/** @brief The value for an environment, a side and an order type, or null. */
template <class T>
const T* pick(const Varied<T>& cases, std::string_view env, std::string_view side, std::string_view type = {}) {
  const auto* one = picked(cases, env, side, type);
  return one == nullptr ? nullptr : &one->value_;
}

/** @brief A header or a request field. */
struct Field {
  std::string name_;
  Varied<Template> value_;
};

/** @brief A path's literal text, or a request field sent in it. */
struct Segment {
  bool field_{false};
  std::string text_;
};

using Path = std::vector<Segment>;

/** @brief Where a request's fields go. */
enum class Body {
  QUERY,
  JSON,
  FORM,
};

/** @brief A value a condition admits: a status range or a field's text, for one environment or all. */
struct Lit {
  std::string env_;
  int low_{0};
  int high_{0};
  std::string text_;
  /** @brief `text` (a non-empty JSON string), `absent`, `object`, `natural` or `uuid`: the field's kind, not its text. */
  std::string is_;
  /** @brief The text of a JSON number or boolean, not of a string. */
  bool json_{false};
};

inline Lit status(std::string env, int low, int high) {
  return Lit{std::move(env), low, high, {}, {}};
}

inline Lit equals(std::string env, std::string text) {
  return Lit{std::move(env), 0, 0, std::move(text), {}};
}

inline Lit typed(std::string env, std::string text) {
  return Lit{std::move(env), 0, 0, std::move(text), {}, true};
}

inline Lit is(std::string kind) {
  return Lit{{}, 0, 0, {}, std::move(kind)};
}

/** @brief The status, or a field and the values it may have. */
struct Cond {
  bool status_{false};
  std::string path_;
  std::vector<Lit> lits_;
  /** @brief The reply's code, as `[response] code` reads it. */
  bool code_{false};
};

/** @brief Conditions that must all hold. */
using Pred = std::vector<Cond>;

/** @brief An acknowledgement field; empty when absent or `""`, and with `zero_` a zero. */
struct Ack {
  std::string path_;
  bool zero_{false};
  /** @brief A number zero is empty too, not only a text of zeros. */
  bool number_zero_{false};
};

/** @brief A reply path and its texts, or `{symbol}`, or with `at_least_` a number not below the quantity. */
struct Require {
  std::string path_;
  std::vector<std::string> texts_;
  bool at_least_{false};
  /** @brief The JSON kind a value is: `s`tring, `n`umber or `b`oolean. */
  char kind_{'s'};
};

/** @brief A reply that proves an order was declined. */
struct Refusal {
  std::string name_;
  Pred pred_;
  std::vector<Ack> acknowledgement_;
  atl::ErrorCategory category_{atl::ErrorCategory::INVALID_ARGUMENT};
  /** @brief An order of the other side waits. */
  bool opposing_{false};
  /** @brief `as` states the category, kept for a reply that cannot be read. */
  bool stated_{false};
};

/** @brief A reply field read as a word. */
struct Word {
  std::string word_;
  std::string path_;
  std::string table_;
  Format format_{Format::NONE};
  std::string pattern_;
  bool unsigned_{false};
  /** @brief `optional`: a word the engine needs may be absent. */
  bool optional_{false};
  /** @brief `required`: a word the engine may go without must be there. */
  bool required_{false};
};

/** @brief A reply field or header and its values. */
struct Flag {
  std::string path_;
  std::vector<std::string> values_;
};

/** @brief A field sent on each page: `first_` on the first, `next_` on the others. */
struct PageField {
  std::string field_;
  std::optional<std::string> first_;
  std::string next_;
};

/** @brief A request field sent back from a reply field. */
struct Carry {
  std::string field_;
  std::string from_;
};

/** @brief How a listing asks for its next page and knows its last. */
struct Paging {
  std::vector<PageField> request_;
  std::optional<Flag> more_;
  std::optional<Flag> last_;
  bool absent_last_{false};
  std::vector<Carry> carry_;
  std::size_t full_page_{0};
  int max_pages_{100};
  /** @brief Any value but `more_`'s, or none, ends the listing. */
  bool last_other_{false};
  /** @brief A page of fewer rows is the last; 0 for none. */
  std::size_t page_size_{0};
  /** @brief Bars: the next page is before the page's oldest row plus this many milliseconds, ending at its day. */
  std::optional<long long> back_;
  bool same_day_{false};
  /** @brief Bars page without `page_through_`. */
  bool always_{false};
  /** @brief Where the next page cannot be asked for, the bars so far, with the last cursor. */
  bool partial_{false};
  /** @brief A carried body field that is not a JSON string, null or absent fails a read that goes on. */
  bool text_cursor_{false};
};

/** @brief What a call reads when a row pick finds no row. */
enum class NoMatch {
  FAIL,
  NOT_LISTED,
  ZERO,
};

struct Call {
  std::string name_;
  std::string host_{"rest"};
  http::verb method_{http::verb::get};
  Varied<Path> path_;
  std::vector<Field> headers_;
  std::vector<Field> request_;
  Body body_{Body::QUERY};
  std::vector<Word> response_;
  std::string rows_;
  std::optional<Paging> paging_;
  std::optional<Pred> ok_;
  std::vector<Refusal> refused_;
  /** @brief Replies whose outcome is unknown, never a refusal. */
  std::vector<Pred> unknown_;
  /** @brief Reply paths that repeat a request field; with `absent_` the reply lacks it when it was not sent. */
  struct Echo {
    std::string path_;
    std::string field_;
    bool absent_{false};
  };
  std::vector<Echo> echo_;
  /** @brief Buying power: the currencies it is priced in; the market's alone when empty. */
  std::vector<std::string> currencies_;
  std::string incomplete_;
  /** @brief Holdings: `sellable` covers the whole holding. */
  bool whole_holding_{false};
  NoMatch no_match_{NoMatch::FAIL};
  /** @brief Calls that replace this one for an interval, an environment or a bound today, the most words first. */
  std::vector<Call> cases_;
  std::string when_interval_;
  std::string when_env_;
  bool when_today_{false};
  /** @brief Bars: stamped at the close, the forming bar dropped, never adjusted, rows newest first. */
  bool close_stamp_{false};
  bool drop_in_progress_{false};
  /** @brief Bars: a row stamped after the asked `before`, or now, is dropped; or one at or after a page's sent bound fails. */
  bool drop_later_{false};
  bool later_fails_{false};
  /** @brief With `later_fails_`, only a bar after the bound fails: the bound is inclusive. */
  bool later_after_{false};
  /** @brief Bars: the oldest bar's time is the series' cursor where the last page offered more. */
  bool cursor_oldest_{false};
  bool never_adjusted_{false};
  bool newest_first_{false};
  /** @brief Rows left out, and the only rows read. */
  std::optional<Pred> skip_;
  std::optional<Pred> keep_;
  /** @brief The word no two rows of a listing may share, or `reference`. */
  std::string unique_;
  /** @brief Every row holds one of these, and no kept row holds one of these, or the read fails. */
  std::vector<Pred> require_;
  std::vector<Pred> fail_;
  /** @brief A reply without rows is an empty page. */
  bool rows_optional_{false};
  /** @brief Rows that are null are an empty page too. */
  bool rows_null_{false};
  /** @brief Instrument: what the reply's fields must hold. */
  std::vector<Require> fields_;
  /** @brief Order history: the most dates one request covers; 0 for no limit. */
  int max_days_{0};
  /** @brief Bars: the most one request asks for without `page_through_`; 0 for no limit. */
  int max_count_{0};
  /** @brief A listed order's status from the first rule that holds: a status, or a field's word. */
  struct StatusRule {
    Pred when_;
    struct Compare {
      std::string left_;
      char op_{'='};
      std::string right_;
    };
    std::vector<Compare> compare_;
    std::string is_;
    std::string read_;
  };
  std::vector<StatusRule> status_;
  /** @brief Number words compared, beside `skip_` and `keep_`. */
  std::vector<StatusRule::Compare> skip_compare_;
  std::vector<StatusRule::Compare> keep_compare_;
  /** @brief A public call, never signed. */
  bool unsigned_{false};
  /** @brief Place: the most decimals of the quantity and of the price, -1 for any; the price on the price rule. */
  int quantity_decimals_{-1};
  int price_decimals_{-1};
  /** @brief The decimals as written, trailing zeros included. */
  bool exact_decimals_{false};
  bool on_tick_{false};
  /** @brief Place: the least and the most price times quantity; empty for no limit. */
  std::string least_total_;
  std::string most_total_;
  /** @brief Place: an order holding every word of one entry (side, type, time in force, venue) is refused. */
  Varied<std::vector<std::string>> refuse_;
  /** @brief A word's value where the reply reads none. */
  std::map<std::string, std::string> constants_;
  /** @brief Holdings: a currency's totals, read from the first page's root by these paths. */
  struct Total {
    std::string currency_;
    std::string purchase_;
    std::string market_;
    std::string profit_loss_;
  };
  std::vector<Total> totals_;
  /** @brief Listings: the average as filled amount over filled, to this many decimals, where none is read; -1 for none. */
  int average_{-1};
  bool last_totals_{false};
};

/** @brief A read made before an order is placed; the order is sent only where it succeeds and its reply holds. */
struct Before {
  std::string name_;
  Call call_;
  /** @brief Made for this side only; empty for both. */
  std::string side_;
  /** @brief The refusal a 404 is. */
  std::string missing_;
  std::vector<Require> require_;
  /** @brief A failed require is `CANCELLED`: the order may be offered again. */
  bool cancelled_{false};
};

/** @brief The trading days a call returns, or with `always_` every day open all day, with no call. */
struct Calendar {
  Call call_;
  /** @brief The days asked from the first; 0 for no bound. */
  int covers_{0};
  /** @brief With no date asked, the first is today less this many days. */
  int earlier_{0};
  /** @brief A covered date no row lists is closed, and every listed row open. */
  bool unlisted_{false};
  bool always_{false};
  /** @brief The last answer serves while it has a row for the first day asked. */
  bool reuse_{false};
  Pred open_;
  Pred closed_;
  /** @brief Named days by path, `true` where `open_` and `closed_` read it, under the object at `parent_`. */
  std::vector<std::pair<std::string, bool>> days_;
  std::string parent_;
};

/** @brief How calls are signed: Ed25519 over the query, or a JWT (HS512) with a hash of the fields. */
struct Signing {
  bool jwt_{false};
  Template key_;
  Template access_;
};

/** @brief A host's URL, for an environment or all. */
struct Host {
  std::string name_;
  Varied<std::string> urls_;
  /** @brief The requests it takes, paced before sending; none for no pacing. */
  std::optional<atl::network::RateLimitBudget> budget_;
};

/** @brief A broker's codes for one field, and their words. */
struct Table {
  std::string field_;
  /** @brief Sent and read; a word sends its first code, and a code of several words reads as none. */
  std::vector<std::pair<std::string, std::string>> codes_;
  /** @brief Read, never sent. */
  std::vector<std::pair<std::string, std::string>> read_;
  /** @brief Words that leave the field out. */
  std::vector<std::string> omit_;
  /** @brief A reply's text reads as the code it holds. */
  bool contains_{false};
};

/** @brief A symbol: its prefix and suffix, and between them `low_` to `high_` of `characters_`. */
struct Shape {
  std::string prefix_;
  std::string suffix_;
  std::string characters_;
  std::size_t low_{1};
  std::size_t high_{64};
};

struct Spec {
  std::string name_;
  atl::Country country_{atl::Country::US};
  atl::Venue venue_{atl::Venue::UNSPECIFIED};
  std::string currency_;
  std::optional<Shape> symbol_;
  /** @brief What an instrument reply does not state: its lot, and its price rule, `krx`, `us equity` or bands. */
  std::string lot_;
  std::string price_rule_;
  std::vector<std::pair<std::string, std::string>> bands_;
  /** @brief A row's country by its currency, where it reads no country. */
  std::map<std::string, std::string> countries_;
  /** @brief Login fields of a fixed number of digits. */
  std::map<std::string, std::size_t> digits_;
  std::chrono::minutes utc_offset_{0};
  /** @brief `America/New_York` for its daylight time; otherwise `utc_offset_` holds all year. */
  std::string time_zone_;
  std::vector<atl::BarInterval> intervals_;
  std::vector<std::string> environments_;
  std::vector<Host> hosts_;
  std::vector<Field> headers_;
  Pred ok_;
  std::string code_;
  /** @brief The code inside the field's text, between the text before `{}` and the text after. */
  std::string code_pattern_;
  /** @brief Fields and their patterns read in order where `code_` gives no code. */
  std::vector<std::pair<std::string, std::string>> codes_;
  std::string message_;
  std::vector<Pred> unauthorized_;
  std::vector<Pred> rate_limited_;
  /** @brief Each `rate_limited_` reply's wait in seconds where no header states one; 0 for none. */
  std::vector<long long> waits_;
  /** @brief Whether an order's reply that matches the rate-limited reply of the same index holds its host's budget. */
  std::vector<bool> paces_;
  /** @brief Whether the rate-limited reply of the same index waits as long as its message states, where that is longer. */
  std::vector<bool> stated_;
  /** @brief The header with the wait in seconds, or with `retry_at_` the epoch second it ends. */
  std::string retry_;
  bool retry_at_{false};
  /** @brief A header wait of zero or less is none, and one over a day a day. */
  bool retry_unless_zero_{false};
  /** @brief A reply that is not a JSON object is unreadable. */
  bool object_{false};
  std::vector<std::string> parts_;
  std::vector<std::string> separators_;
  std::vector<Table> tables_;
  std::optional<Call> token_;
  std::optional<Signing> signing_;
  Call quote_;
  Call bars_;
  Call holdings_;
  Call instrument_;
  std::optional<Call> buying_power_;
  Call place_;
  Call cancel_;
  Call working_orders_;
  Call order_history_;
  std::vector<Before> before_;
  std::optional<Calendar> calendar_;
};

/** @brief The login's values and the options', each as text; none when not given. */
struct Settings {
  std::map<std::string, std::optional<std::string>> login_;
  std::map<std::string, std::optional<std::string>> options_;
};

inline std::optional<std::string> setting(const std::string& value) {
  return value;
}

inline std::optional<std::string> setting(long long value) {
  return std::to_string(value);
}

inline std::optional<std::string> setting(double value) {
  char buffer[40];
  std::snprintf(buffer, sizeof buffer, "%.15g", value);
  return std::string(buffer);
}

inline std::optional<std::string> setting(bool value) {
  return std::string(value ? "true" : "false");
}

template <class T>
std::optional<std::string> setting(const std::optional<T>& value) {
  return value ? setting(*value) : std::nullopt;
}

/** @brief An error carried out whole. */
struct Failure {
  atl::BrokerError error_;
};

/** @brief Throws a refusal made before anything was sent. */
[[noreturn]] inline void refuse(std::string code, std::string message) {
  throw Failure{atl::adapter::local_refusal(std::move(code), std::move(message))};
}

/** @brief A signature that could not be made: nothing is sent, and the message never holds the key. */
[[noreturn]] inline void unsigned_request(const std::string& why) {
  auto error = atl::adapter::local_refusal("signing_failed", "not sent: " + why);
  error.category_ = atl::ErrorCategory::AUTHENTICATION;
  throw Failure{std::move(error)};
}

inline std::string base64(std::string_view input, bool url = false) {
  std::string out(4 * ((input.size() + 2) / 3) + 1, '\0');
  const auto count = EVP_EncodeBlock(
    reinterpret_cast<unsigned char*>(out.data()), reinterpret_cast<const unsigned char*>(input.data()),
    static_cast<int>(input.size())
  );
  out.resize(static_cast<std::size_t>(count));
  if (url) {
    std::replace(out.begin(), out.end(), '+', '-');
    std::replace(out.begin(), out.end(), '/', '_');
    out.erase(out.find_last_not_of('=') + 1);
  }
  return out;
}

/** @brief An Ed25519 signature of a payload, in base64, with an unencrypted PEM key or its base64 body alone. */
inline std::string ed25519(std::string_view text, std::string_view payload) {
  constexpr std::string_view space = " \t\r\n";
  text.remove_prefix(std::min(text.find_first_not_of(space), text.size()));
  text = text.substr(0, text.find_last_not_of(space) + 1);
  const std::string pem = text.find("-----BEGIN") != std::string_view::npos ?
    std::string(text) + "\n" :
    "-----BEGIN PRIVATE KEY-----\n" + std::string(text) + "\n-----END PRIVATE KEY-----\n";
  std::unique_ptr<BIO, decltype(&BIO_free)> bio(BIO_new_mem_buf(pem.data(), static_cast<int>(pem.size())), &BIO_free);
  std::unique_ptr<EVP_PKEY, decltype(&EVP_PKEY_free)> key(
    bio ?
      PEM_read_bio_PrivateKey(
        bio.get(), nullptr,
        [](char*, int, int, void*) {
          return -1;
        },
        nullptr
      ) :
      nullptr,
    &EVP_PKEY_free
  );
  if (!key || EVP_PKEY_get_id(key.get()) != EVP_PKEY_ED25519) {
    unsigned_request("the signing key is not an unencrypted Ed25519 PEM private key");
  }
  std::unique_ptr<EVP_MD_CTX, decltype(&EVP_MD_CTX_free)> context(EVP_MD_CTX_new(), &EVP_MD_CTX_free);
  unsigned char signature[64];
  std::size_t length = sizeof(signature);
  if (
    !context || EVP_DigestSignInit(context.get(), nullptr, nullptr, nullptr, key.get()) != 1 ||
    EVP_DigestSign(
      context.get(), signature, &length, reinterpret_cast<const unsigned char*>(payload.data()), payload.size()
    ) != 1
  ) {
    unsigned_request("Ed25519 signing failed");
  }
  return base64(std::string_view(reinterpret_cast<const char*>(signature), length));
}

/** @brief A JWT signed with HMAC SHA-512, its claims the access key, a fresh nonce and the fields' hash. */
inline std::string jwt_hs512(const std::string& secret, const std::string& access, const std::string& fields) {
  std::array<unsigned char, 16> random{};
  if (RAND_bytes(random.data(), static_cast<int>(random.size())) != 1) {
    unsigned_request("no random bytes for a nonce");
  }
  random[6] = static_cast<unsigned char>((random[6] & 0x0F) | 0x40);
  random[8] = static_cast<unsigned char>((random[8] & 0x3F) | 0x80);
  static constexpr char hex[] = "0123456789abcdef";
  std::string nonce;
  for (std::size_t index = 0; index < random.size(); ++index) {
    nonce += std::string(index == 4 || index == 6 || index == 8 || index == 10 ? "-" : "") + hex[random[index] >> 4] +
      hex[random[index] & 0x0F];
  }
  json::object claims;
  claims["access_key"] = access;
  claims["nonce"] = nonce;
  if (!fields.empty()) {
    std::array<unsigned char, EVP_MAX_MD_SIZE> digest{};
    unsigned length = 0;
    if (EVP_Digest(fields.data(), fields.size(), digest.data(), &length, EVP_sha512(), nullptr) != 1) {
      unsigned_request("SHA-512 failed");
    }
    std::string hash;
    for (unsigned index = 0; index < length; ++index) {
      hash += std::string(1, hex[digest[index] >> 4]) + hex[digest[index] & 0x0F];
    }
    claims["query_hash"] = hash;
    claims["query_hash_alg"] = "SHA512";
  }
  auto message = base64(R"({"alg":"HS512","typ":"JWT"})", true) + "." + base64(json::serialize(claims), true);
  std::array<unsigned char, EVP_MAX_MD_SIZE> mac{};
  std::size_t length = 0;
  if (
    EVP_Q_mac(
      nullptr, "HMAC", nullptr, "SHA512", nullptr, secret.data(), secret.size(),
      reinterpret_cast<const unsigned char*>(message.data()), message.size(), mac.data(), mac.size(), &length
    ) == nullptr
  ) {
    unsigned_request("HMAC-SHA512 failed");
  }
  return message + "." + base64(std::string_view(reinterpret_cast<const char*>(mac.data()), length), true);
}

/** @brief A row pick that found no row, where the call reads that as zero. */
struct Unmatched : std::runtime_error {
  using std::runtime_error::runtime_error;
};

/** @brief An unknown outcome, or an unreadable reply. */
inline atl::BrokerError unknown(std::string message, int status = 0) {
  atl::BrokerError error;
  error.category_ = atl::ErrorCategory::PROTOCOL;
  error.reached_broker_ = true;
  error.http_status_ = status;
  error.message_ = std::move(message);
  return error;
}

inline long long days_from_civil(long long year, unsigned month, unsigned day) {
  year -= month <= 2 ? 1 : 0;
  const long long era = (year >= 0 ? year : year - 399) / 400;
  const auto year_of_era = static_cast<unsigned>(year - era * 400);
  const unsigned day_of_year = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1;
  const unsigned day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
  return era * 146097 + static_cast<long long>(day_of_era) - 719468;
}

/** @brief A date or a time read from text; a part not in its format is absent. */
struct Stamp {
  std::optional<atl::Date> date_;
  std::optional<long long> millis_; // from local midnight
  std::optional<std::chrono::system_clock::time_point> instant_;
};

/** @brief Writes an instant in a format, at a UTC offset. */
inline std::string format_time(
  std::chrono::system_clock::time_point at, Format format, const std::string& pattern, std::chrono::minutes offset
) {
  const auto millis = std::chrono::duration_cast<std::chrono::milliseconds>(at.time_since_epoch()).count();
  if (format == Format::EPOCH_MS) {
    return std::to_string(millis);
  }
  const long long seconds = (millis >= 0 ? millis : millis - 999) / 1000;
  if (format == Format::EPOCH_S) {
    return std::to_string(seconds);
  }
  const bool utc = format == Format::RFC3339;
  const long long local = utc ? millis : millis + offset.count() * 60000LL;
  const long long days = (local >= 0 ? local : local - 86399999) / 86400000;
  const long long in_day = local - days * 86400000;
  const auto date = atl::date_from_epoch_days(days);
  const std::string shape = utc ? "YYYY-MM-DDTHH:mm:ss" : pattern;
  std::string out;
  for (std::size_t at_char = 0; at_char < shape.size();) {
    const auto put = [&](std::size_t width, long long number) {
      const auto digits = std::to_string(number);
      out += std::string(digits.size() < width ? width - digits.size() : 0, '0') + digits;
    };
    if (shape.compare(at_char, 4, "YYYY") == 0) {
      put(4, date.year_);
      at_char += 4;
    } else if (shape.compare(at_char, 3, "SSS") == 0) {
      put(3, in_day % 1000);
      at_char += 3;
    } else if (shape.compare(at_char, 2, "MM") == 0) {
      put(2, date.month_);
      at_char += 2;
    } else if (shape.compare(at_char, 2, "DD") == 0) {
      put(2, date.day_);
      at_char += 2;
    } else if (shape.compare(at_char, 2, "HH") == 0) {
      put(2, in_day / 3600000);
      at_char += 2;
    } else if (shape.compare(at_char, 2, "mm") == 0) {
      put(2, in_day / 60000 % 60);
      at_char += 2;
    } else if (shape.compare(at_char, 2, "ss") == 0) {
      put(2, in_day / 1000 % 60);
      at_char += 2;
    } else {
      out += shape[at_char++];
    }
  }
  return utc ? out + "Z" : out;
}

inline std::string format_date(const atl::Date& date, const std::string& pattern) {
  const auto days = days_from_civil(date.year_, date.month_, date.day_);
  return format_time(
    std::chrono::system_clock::time_point{} + std::chrono::hours(24 * days), Format::PATTERN, pattern,
    std::chrono::minutes(0)
  );
}

inline long long digits(std::string_view text, std::size_t from, std::size_t count) {
  if (from + count > text.size()) {
    return -1;
  }
  long long out = 0;
  for (std::size_t index = from; index < from + count; ++index) {
    if (text[index] < '0' || text[index] > '9') {
      return -1;
    }
    out = out * 10 + (text[index] - '0');
  }
  return out;
}

/** @brief Reads a date or a time in a format. @throws std::runtime_error when the text is not in it. */
inline Stamp parse_time(std::string_view text, Format format, const std::string& pattern) {
  const auto bad = [&] {
    return std::runtime_error("`" + std::string(text) + "` is not a time in its format");
  };
  Stamp out;
  if (format == Format::EPOCH_S || format == Format::EPOCH_MS) {
    const auto number = digits(text, 0, text.size());
    if (text.empty() || number < 0) {
      throw bad();
    }
    out.instant_ = std::chrono::system_clock::time_point{} +
      std::chrono::milliseconds(format == Format::EPOCH_S ? number * 1000 : number);
    return out;
  }
  long long year = -1, month = -1, day = -1, hour = -1, minute = -1, second = 0, milli = 0;
  std::size_t at = 0;
  if (format == Format::RFC3339) {
    year = digits(text, 0, 4);
    month = digits(text, 5, 2);
    day = digits(text, 8, 2);
    hour = digits(text, 11, 2);
    minute = digits(text, 14, 2);
    second = digits(text, 17, 2);
    if (
      text.size() < 20 || text[4] != '-' || text[7] != '-' || (text[10] != 'T' && text[10] != 't' && text[10] != ' ') ||
      text[13] != ':' || text[16] != ':'
    ) {
      throw bad();
    }
    at = 19;
    if (text[at] == '.') {
      std::size_t end = at + 1;
      while (end < text.size() && text[end] >= '0' && text[end] <= '9') {
        ++end;
      }
      milli = digits((std::string(text.substr(at + 1, end - at - 1)) + "000").substr(0, 3), 0, 3);
      at = end;
    }
    long long offset = 0;
    const auto zone = text.substr(at);
    if (zone == "Z" || zone == "z") {
      offset = 0;
    } else if (
      zone.size() == 6 && (zone[0] == '+' || zone[0] == '-') && zone[3] == ':' && digits(zone, 1, 2) >= 0 &&
      digits(zone, 4, 2) >= 0
    ) {
      offset = (zone[0] == '-' ? -1 : 1) * (digits(zone, 1, 2) * 60 + digits(zone, 4, 2));
    } else {
      throw bad();
    }
    if (
      year < 0 || month < 1 || month > 12 || day < 1 || day > 31 || hour < 0 || hour > 23 || minute < 0 ||
      minute > 59 || second < 0 || second > 60 || milli < 0
    ) {
      throw bad();
    }
    const auto days = days_from_civil(year, static_cast<unsigned>(month), static_cast<unsigned>(day));
    out.instant_ = std::chrono::system_clock::time_point{} +
      std::chrono::milliseconds((days * 86400 + hour * 3600 + minute * 60 + second - offset * 60) * 1000 + milli);
    return out;
  }
  for (std::size_t index = 0; index < pattern.size();) {
    const auto take = [&](long long& into, std::size_t width) {
      into = digits(text, at, width);
      if (into < 0) {
        throw bad();
      }
      at += width;
      index += width;
    };
    if (pattern.compare(index, 4, "YYYY") == 0) {
      take(year, 4);
    } else if (pattern.compare(index, 3, "SSS") == 0) {
      take(milli, 3);
    } else if (pattern.compare(index, 2, "MM") == 0) {
      take(month, 2);
    } else if (pattern.compare(index, 2, "DD") == 0) {
      take(day, 2);
    } else if (pattern.compare(index, 2, "HH") == 0) {
      take(hour, 2);
    } else if (pattern.compare(index, 2, "mm") == 0) {
      take(minute, 2);
    } else if (pattern.compare(index, 2, "ss") == 0) {
      take(second, 2);
    } else {
      if (at >= text.size() || text[at] != pattern[index]) {
        throw bad();
      }
      ++at;
      ++index;
    }
  }
  if (at != text.size()) {
    throw bad();
  }
  if (year >= 0) {
    const atl::Date date{static_cast<int>(year), static_cast<unsigned>(month), static_cast<unsigned>(day)};
    if (!atl::is_valid_date(date)) {
      throw bad();
    }
    out.date_ = date;
  }
  if (hour >= 0) {
    if (hour > 23 || minute > 59 || second > 60) {
      throw bad();
    }
    out.millis_ = ((hour * 60 + std::max(minute, 0LL)) * 60 + second) * 1000 + milli;
  }
  return out;
}

inline std::chrono::system_clock::time_point instant(
  const atl::Date& date, long long millis, std::chrono::minutes offset
) {
  const auto days = days_from_civil(date.year_, date.month_, date.day_);
  return std::chrono::system_clock::time_point{} + std::chrono::milliseconds(days * 86400000 + millis) - offset;
}

inline atl::Date local_date(std::chrono::system_clock::time_point at, std::chrono::minutes offset) {
  const auto millis = std::chrono::duration_cast<std::chrono::milliseconds>(at.time_since_epoch() + offset).count();
  return atl::date_from_epoch_days((millis >= 0 ? millis : millis - 86399999) / 86400000);
}

/** @brief Whether a path from a reply's root reaches a value, lacks it, leaves the body, or picks no row. */
enum class Found {
  ABSENT,
  VALUE,
  LEFT,
  UNMATCHED,
};

/** @brief The text a pick's `{name}` stands for. */
using Lookup = std::function<std::optional<std::string>(std::string_view)>;

inline std::optional<std::string> text_of(const json::value& value);

/**
 * @brief A field at a dotted path: object keys, array indexes, and `name[first|last field=value]` row picks.
 * @param past Set where an index is past the array's end, which is absent.
 */
inline Found find(
  const json::value* root, std::string_view path, const json::value*& out, const Lookup& lookup = {},
  bool* past = nullptr
) {
  out = nullptr;
  if (root == nullptr) {
    return Found::LEFT;
  }
  const json::value* at = root;
  while (!path.empty()) {
    const auto open = path.find('[');
    auto dot = path.find('.');
    if (open < dot) {
      dot = path.find('.', path.find(']', open));
    }
    const auto step = path.substr(0, dot);
    path = dot == std::string_view::npos ? std::string_view{} : path.substr(dot + 1);
    const auto key = step.substr(0, step.find('['));
    if (!key.empty() && at->is_array() && key.find_first_not_of("0123456789") == std::string_view::npos) {
      const auto index = std::stoul(std::string(key));
      if (index >= at->as_array().size()) {
        if (past != nullptr) {
          *past = true;
        }
        return Found::ABSENT;
      }
      at = &at->as_array()[index];
    } else if (!key.empty() && !at->is_object()) {
      return Found::LEFT;
    } else if (!key.empty() && (at = at->as_object().if_contains(key)) == nullptr) {
      return Found::ABSENT;
    }
    if (key.size() == step.size()) {
      continue;
    }
    if (!at->is_array()) {
      return Found::LEFT;
    }
    auto pick = step.substr(key.size() + 1, step.size() - key.size() - 2);
    const bool first = pick.substr(0, 6) == "first ";
    const bool last = pick.substr(0, 5) == "last ";
    pick.remove_prefix(first ? 6 : last ? 5 : 0);
    const auto equals = pick.find('=');
    const auto name = pick.substr(0, equals);
    auto wanted = std::optional<std::string>(pick.substr(equals + 1));
    if (!wanted->empty() && wanted->front() == '{') {
      wanted = lookup ? lookup(std::string_view(*wanted).substr(1, wanted->size() - 2)) : std::nullopt;
    }
    const json::value* chosen = nullptr;
    int matches = 0;
    for (const auto& row : at->as_array()) {
      const json::value* field = nullptr;
      if (row.is_object()) {
        find(&row, name, field);
      }
      if (wanted && field != nullptr && text_of(*field) == wanted && (chosen == nullptr || last)) {
        chosen = &row;
      }
      matches += wanted && field != nullptr && text_of(*field) == wanted ? 1 : 0;
    }
    if (chosen == nullptr) {
      return Found::UNMATCHED;
    }
    if (matches > 1 && !first && !last) {
      return Found::LEFT;
    }
    at = chosen;
  }
  out = at;
  return Found::VALUE;
}

/** @brief Whether a value is a JSON number with a fraction or an exponent, kept as its text by `parse_exact`. */
// Every check that a reply value is a JSON string excludes these, as `text_of` and `unacknowledged` do.
inline bool fraction(const json::value& value) {
  return value.is_string() && !value.as_string().empty() && value.as_string()[0] == '\xFF';
}

/** @brief A body's JSON with each fraction or exponent kept as its text, marked with a byte UTF-8 never holds. */
inline std::optional<json::value> parse_exact(std::string_view body) {
  boost::system::error_code failed;
  auto typed = json::parse(body, failed);
  if (failed) {
    return std::nullopt;
  }
  std::string marked;
  bool quoted = false;
  for (std::size_t at = 0; at < body.size(); ++at) {
    const char ch = body[at];
    if (quoted) {
      marked += ch;
      if (ch == '\\') {
        marked += body[++at];
      }
      quoted = ch != '"';
    } else if (ch == '-' || (ch >= '0' && ch <= '9')) {
      const auto end = std::min(body.find_first_not_of("0123456789+-.eE", at), body.size());
      const auto number = body.substr(at, end - at);
      const bool exact = number.find_first_of(".eE") != std::string_view::npos;
      marked += exact ? "\"\xFF" : "";
      marked += number;
      marked += exact ? "\"" : "";
      at = end - 1;
    } else {
      quoted = ch == '"';
      marked += ch;
    }
  }
  if (marked.size() == body.size()) {
    return typed;
  }
  json::parse_options options;
  options.allow_invalid_utf8 = true;
  auto exact = json::parse(marked, failed, {}, options);
  return failed ? std::nullopt : std::optional<json::value>(std::move(exact));
}

/** @brief A JSON number's text without its exponent: `1.5E-4` is `0.00015`. */
inline std::string unexponent(const std::string& text) {
  const auto e = text.find_first_of("eE");
  if (e == std::string::npos) {
    return text;
  }
  const std::string sign = text[0] == '-' ? "-" : "";
  auto digits = text.substr(sign.size(), e - sign.size());
  auto point = digits.find('.');
  if (point == std::string::npos) {
    point = digits.size();
  } else {
    digits.erase(point, 1);
  }
  const long shift = static_cast<long>(point) + std::stol(text.substr(e + 1));
  if (shift < -40 || shift > 40) {
    throw std::runtime_error("`" + text + "` is out of range");
  }
  digits.insert(0, static_cast<std::size_t>(shift < 1 ? 1 - shift : 0), '0');
  const auto at = static_cast<std::size_t>(std::max(shift, 1L));
  digits.resize(std::max(digits.size(), at), '0');
  return sign + digits.substr(0, at) + "." + digits.substr(at);
}

/** @brief A value's text as written: a string, an integer or a boolean. */
inline std::optional<std::string> text_of(const json::value& value) {
  if (fraction(value)) {
    return std::nullopt;
  }
  if (value.is_string()) {
    return std::string(value.as_string());
  }
  if (value.is_int64()) {
    return std::to_string(value.as_int64());
  }
  if (value.is_uint64()) {
    return std::to_string(value.as_uint64());
  }
  if (value.is_bool()) {
    return std::string(value.as_bool() ? "true" : "false");
  }
  return std::nullopt;
}

/** @brief Whether a text is a UUID in its 36-character form. */
inline bool uuid(std::string_view id) {
  for (std::size_t i = 0; i < id.size(); ++i) {
    const bool dash = i == 8 || i == 13 || i == 18 || i == 23;
    if (dash ? id[i] != '-' : !std::isxdigit(static_cast<unsigned char>(id[i]))) {
      return false;
    }
  }
  return id.size() == 36;
}

/** @brief The longest wait cap. */
constexpr long long day_seconds = 86400;

/**
 * @brief The longest wait a message states in seconds, minutes or hours, English or Korean, at most a day; 0 for none.
 *   Adjacent parts in descending units are one wait: `1분 30초` is 90 seconds.
 */
inline long long stated_wait(std::string_view text) {
  long long longest = 0;
  long long current = 0;
  long long last_unit = 0;
  std::size_t last_end = 0;
  for (std::size_t i = 0; i < text.size();) {
    if (!std::isdigit(static_cast<unsigned char>(text[i]))) {
      ++i;
      continue;
    }
    const auto start = i;
    long long value = 0;
    while (i < text.size() && std::isdigit(static_cast<unsigned char>(text[i]))) {
      value = std::min(value * 10 + (text[i++] - '0'), day_seconds);
    }
    while (i < text.size() && text[i] == ' ') {
      ++i;
    }
    const auto rest = text.substr(i);
    std::size_t length = 0;
    const auto word = [&](std::string_view unit) {
      if (rest.size() < unit.size()) {
        return false;
      }
      for (std::size_t k = 0; k < unit.size(); ++k) {
        if (static_cast<char>(std::tolower(static_cast<unsigned char>(rest[k]))) != unit[k]) {
          return false;
        }
      }
      const bool ascii = static_cast<unsigned char>(unit[0]) < 0x80;
      if (ascii && unit.size() == 1 && rest.size() > 1 && std::isalpha(static_cast<unsigned char>(rest[1]))) {
        return false;
      }
      length = unit.size();
      while (ascii && length < rest.size() && std::isalpha(static_cast<unsigned char>(rest[length]))) {
        ++length;
      }
      return true;
    };
    long long unit = 0;
    if (word("ms") || word("milli")) {
      unit = 0;
    } else if (word("sec") || word("s") || word("\xEC\xB4\x88")) {
      unit = 1;
    } else if (word("min") || word("m") || word("\xEB\xB6\x84")) {
      unit = 60;
    } else if (word("hour") || word("hr") || word("h") || word("\xEC\x8B\x9C\xEA\xB0\x84")) {
      unit = 3600;
    }
    if (unit == 0) {
      continue;
    }
    std::string gap;
    for (const char ch : text.substr(last_end, start - last_end)) {
      if (ch != ' ' && ch != ',') {
        gap += static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
      }
    }
    if (last_unit != 0 && unit < last_unit && (gap.empty() || gap == "and")) {
      current = std::min(current + value * unit, day_seconds);
    } else {
      longest = std::max(longest, current);
      current = std::min(value * unit, day_seconds);
    }
    last_unit = unit;
    i += length;
    last_end = i;
  }
  return std::max(longest, current);
}

/** @brief A number: a JSON number, or a string with spaces and leading zeros. @throws std::runtime_error. */
inline std::optional<atl::Decimal64> number_of(const json::value& value, bool unsigned_ = false) {
  if (value.is_null()) {
    return std::nullopt;
  }
  std::string written;
  if (fraction(value)) {
    written = unexponent(std::string(value.as_string()).substr(1));
  } else if (value.is_string() || value.is_int64() || value.is_uint64()) {
    written = *text_of(value);
  } else {
    throw std::runtime_error("not a number");
  }
  const auto first = written.find_first_not_of(' ');
  if (first == std::string::npos) {
    return std::nullopt;
  }
  written = written.substr(first, written.find_last_not_of(' ') - first + 1);
  std::string sign;
  if (written.front() == '-' || written.front() == '+') {
    sign = written.front() == '-' && !unsigned_ ? "-" : "";
    written.erase(0, 1);
  }
  while (written.size() > 1 && written[0] == '0' && written[1] != '.') {
    written.erase(0, 1);
  }
  try {
    return atl::Decimal64::parse(sign + written);
  } catch (const std::exception&) {
    throw std::runtime_error("`" + sign + written + "` is not a number");
  }
}
/** @brief Percent-encodes all but the unreserved characters; a query key keeps its brackets, as `states[]`. */
/** @brief Percent-encodes all but the unreserved characters, and a query key's brackets, as `states[]`, too. */
inline std::string encode(std::string_view value, bool key = false) {
  static constexpr char hex[] = "0123456789ABCDEF";
  std::string out;
  for (const unsigned char ch : value) {
    if (
      (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z') || (ch >= '0' && ch <= '9') || ch == '-' || ch == '.' ||
      ch == '_' || ch == '~' || (key && (ch == '[' || ch == ']'))
    ) {
      out.push_back(static_cast<char>(ch));
    } else {
      out.push_back('%');
      out.push_back(hex[ch >> 4]);
      out.push_back(hex[ch & 0x0F]);
    }
  }
  return out;
}

inline std::optional<std::string> header(const atl::network::HttpResponse& reply, std::string_view name) {
  const auto found = reply.base().find(boost::beast::string_view(name.data(), name.size()));
  if (found == reply.base().end()) {
    return std::nullopt;
  }
  return std::string(found->value());
}

/** @brief A reply: its status, headers and body, read once. */
struct Reply {
  const atl::network::HttpResponse& http_;
  std::optional<json::value> body_;

  explicit Reply(const atl::network::HttpResponse& http) : http_(http), body_(parse_exact(http.body())) {}

  int status() const {
    return static_cast<int>(http_.result_int());
  }

  const json::value* root() const {
    return body_ ? &*body_ : nullptr;
  }

  /** @brief A field's text, or a header's (`headers.NAME`) where `headers` reads them. */
  std::optional<std::string> text(std::string_view path, bool headers = false) const {
    if (headers && path.substr(0, 8) == "headers.") {
      return header(http_, path.substr(8));
    }
    const json::value* value = nullptr;
    if (find(root(), path, value) != Found::VALUE) {
      return std::nullopt;
    }
    return text_of(*value);
  }

  /** @brief Whether a field is a JSON string. */
  bool string(std::string_view path) const {
    const json::value* value = nullptr;
    return find(root(), path, value) == Found::VALUE && value->is_string() && !fraction(*value);
  }

  /** @brief Whether a field or a header is absent; a path through a non-object is not. */
  bool absent(std::string_view path) const {
    if (path.substr(0, 8) == "headers.") {
      return !header(http_, path.substr(8));
    }
    const json::value* value = nullptr;
    return find(root(), path, value) == Found::ABSENT;
  }
};

/** @brief HTTPS, or HTTP to the local machine, through the library's client; one connection per host. */
class Network {
public:
  Network() : tls_(boost::asio::ssl::context::tls_client) {
    tls_.set_default_verify_paths();
    tls_.set_verify_mode(boost::asio::ssl::verify_peer);
  }

  atl::network::HttpResponse send(const Request& request) {
    const bool secure = request.origin_.rfind("https://", 0) == 0;
    const auto authority = request.origin_.substr(secure ? 8 : 7);
    const auto colon = authority.rfind(':');
    const auto host = colon == std::string::npos ? authority : authority.substr(0, colon);
    const auto port = colon == std::string::npos ? std::string(secure ? "443" : "80") : authority.substr(colon + 1);
    std::map<std::string, std::string> headers(request.headers_.begin(), request.headers_.end());
    if (!secure) {
      return plain(host, port, request, headers);
    }
    auto& client = clients_[request.origin_];
    if (!client) {
      client = std::make_unique<atl::network::HttpClient>(ioc_, tls_, host, port);
    }
    return client->request(request.method_, request.target_, request.body_, headers);
  }

private:
  atl::network::HttpResponse plain(
    const std::string& host, const std::string& port, const Request& request,
    const std::map<std::string, std::string>& headers
  ) {
    boost::asio::ip::tcp::resolver resolver(ioc_);
    boost::beast::tcp_stream stream(ioc_);
    stream.connect(resolver.resolve(host, port));
    http::request<http::string_body> out{request.method_, request.target_, 11};
    out.set(http::field::host, host + ":" + port);
    for (const auto& [name, value] : headers) {
      out.set(name, value);
    }
    out.body() = request.body_;
    if (!request.body_.empty()) {
      out.prepare_payload();
    }
    http::write(stream, out);
    boost::beast::flat_buffer buffer;
    atl::network::HttpResponse in;
    http::read(stream, buffer, in);
    boost::system::error_code ignored;
    stream.socket().shutdown(boost::asio::ip::tcp::socket::shutdown_both, ignored);
    return in;
  }

  boost::asio::io_context ioc_;
  boost::asio::ssl::context tls_;
  std::map<std::string, std::unique_ptr<atl::network::HttpClient>> clients_;
};

inline std::string word_of(atl::OrderSide side) {
  return side == atl::OrderSide::BUY ? "buy" : "sell";
}

inline std::string word_of(atl::OrderType type) {
  switch (type) {
    case atl::OrderType::LIMIT:
      return "limit";
    case atl::OrderType::MARKET:
      return "market";
    case atl::OrderType::CONDITIONAL_LIMIT:
      return "conditional limit";
    case atl::OrderType::BEST_LIMIT:
      return "best limit";
    case atl::OrderType::PRIMARY_LIMIT:
      return "primary limit";
    case atl::OrderType::MID_PRICE:
      return "mid price";
    case atl::OrderType::STOP_LIMIT:
      return "stop limit";
    case atl::OrderType::CLOSING_PRICE:
      return "closing price";
    case atl::OrderType::UNKNOWN:
      break;
  }
  return "";
}

inline std::string word_of(atl::TimeInForce lasts) {
  switch (lasts) {
    case atl::TimeInForce::DAY:
      return "day";
    case atl::TimeInForce::IMMEDIATE_OR_CANCEL:
      return "ioc";
    case atl::TimeInForce::FILL_OR_KILL:
      return "fok";
    case atl::TimeInForce::GOOD_TILL_CANCELLED:
      return "gtc";
    case atl::TimeInForce::UNKNOWN:
      break;
  }
  return "";
}

inline atl::TimeInForce lasting_of(std::string_view word);

/** @brief An order type's word, or the type of a pair such as `limit ioc`. */
inline atl::OrderType type_of(std::string_view word) {
  using Type = atl::OrderType;
  word = word.substr(0, word.find(','));
  const auto space = word.rfind(' ');
  if (space != std::string_view::npos && lasting_of(word.substr(space + 1)) != atl::TimeInForce::UNKNOWN) {
    word = word.substr(0, space);
  }
  for (
    const auto type :
    {Type::LIMIT, Type::MARKET, Type::CONDITIONAL_LIMIT, Type::BEST_LIMIT, Type::PRIMARY_LIMIT, Type::MID_PRICE,
      Type::STOP_LIMIT, Type::CLOSING_PRICE}
  ) {
    if (word_of(type) == word) {
      return type;
    }
  }
  return Type::UNKNOWN;
}

/** @brief A time in force's word, or the time in force of a pair such as `limit ioc`. */
inline atl::TimeInForce lasting_of(std::string_view word) {
  using Lasts = atl::TimeInForce;
  word = word.substr(0, word.find(','));
  word = word.substr(word.rfind(' ') == std::string_view::npos ? 0 : word.rfind(' ') + 1);
  for (const auto lasts : {Lasts::DAY, Lasts::IMMEDIATE_OR_CANCEL, Lasts::FILL_OR_KILL, Lasts::GOOD_TILL_CANCELLED}) {
    if (word_of(lasts) == word) {
      return lasts;
    }
  }
  return Lasts::UNKNOWN;
}

/** @brief The index of a word in its list, from 1, or 0 where it is none of them. */
inline std::size_t index_of(std::string_view word, std::initializer_list<std::string_view> words) {
  std::size_t at = 0;
  for (const auto one : words) {
    ++at;
    if (one == word) {
      return at;
    }
  }
  return 0;
}

/** @brief The session after a pair's comma, or of a session word; a pair without one is regular, none unknown. */
inline atl::OrderSession session_of(std::string_view word) {
  using Session = atl::OrderSession;
  const auto comma = word.find(", ");
  const auto named = comma == std::string_view::npos ? word : word.substr(comma + 2);
  static const Session sessions[] = {
    Session::REGULAR, Session::OPENING_AUCTION, Session::CLOSING_AUCTION, Session::PRE_MARKET, Session::AFTER_HOURS,
    Session::AFTER_HOURS_AUCTION, Session::AFTER_MARKET, Session::GTP
  };
  const auto at = index_of(
    named,
    {"regular", "opening auction", "closing auction", "pre market", "after hours", "after hours auction",
      "after market", "gtp"}
  );
  if (at > 0) {
    return sessions[at - 1];
  }
  const bool shape = type_of(word) != atl::OrderType::UNKNOWN || lasting_of(word) != atl::TimeInForce::UNKNOWN;
  return comma == std::string_view::npos && shape ? Session::REGULAR : Session::UNKNOWN;
}

inline atl::SecurityType security_type_of(std::string_view word) {
  const auto at = index_of(
    word,
    {"stock", "foreign stock", "depositary receipt", "infrastructure fund", "reit", "etf", "foreign etf", "etn",
      "stock warrant", "crypto"}
  );
  return static_cast<atl::SecurityType>(at);
}

inline atl::InstrumentStatus listing_of(std::string_view word) {
  return static_cast<atl::InstrumentStatus>(index_of(word, {"scheduled", "active", "delisted"}));
}

inline atl::Venue venue_of(std::string_view word) {
  for (const auto venue : {atl::Venue::KRX, atl::Venue::NXT, atl::Venue::COMBINED}) {
    if (atl::venue_name(venue) == word) {
      return venue;
    }
  }
  return atl::Venue::UNSPECIFIED;
}

/** @brief The value a part of a reference fills. */
inline Name part_name(std::string_view part) {
  if (part == "order_id") {
    return Name::ORDER_ID;
  }
  return part == "branch" ? Name::BRANCH : Name::SYMBOL;
}

inline atl::OrderStatus status_of(std::string_view word) {
  if (word == "open") {
    return atl::OrderStatus::PENDING;
  }
  if (word == "partially filled") {
    return atl::OrderStatus::PARTIAL_FILLED;
  }
  if (word == "filled") {
    return atl::OrderStatus::FILLED;
  }
  if (word == "canceled" || word == "expired") {
    return atl::OrderStatus::CANCELED;
  }
  if (word == "rejected") {
    return atl::OrderStatus::REJECTED;
  }
  if (word == "cancel pending") {
    return atl::OrderStatus::PENDING_CANCEL;
  }
  if (word == "replace pending") {
    return atl::OrderStatus::PENDING_REPLACE;
  }
  if (word == "replaced") {
    return atl::OrderStatus::REPLACED;
  }
  if (word == "cancel rejected") {
    return atl::OrderStatus::CANCEL_REJECTED;
  }
  if (word == "replace rejected") {
    return atl::OrderStatus::REPLACE_REJECTED;
  }
  return atl::OrderStatus::UNKNOWN;
}

/** @brief The values a call's templates send. */
struct Values {
  std::map<Name, std::string> text_;
  /** @brief Bars: those still wanted. */
  long long left_{0};
  std::string side_;
  std::string type_;
  std::optional<std::chrono::system_clock::time_point> before_;
  /** @brief Bars: whether the query pages through; none for other listings. */
  std::optional<bool> through_;
  std::optional<atl::Date> from_;
  std::optional<atl::Date> to_;
};

/** @brief Runs a spec's calls. */
class Engine {
public:
  Engine(const Spec& spec, Settings settings, std::string env, Transport transport, Clock now)
  : spec_(&spec),
    settings_(std::move(settings)),
    env_(std::move(env)),
    transport_(std::move(transport)),
    now_(std::move(now)) {
    if (std::find(spec.environments_.begin(), spec.environments_.end(), env_) == spec.environments_.end()) {
      throw std::invalid_argument(spec.name_ + " has no environment `" + env_ + "`");
    }
    if (!now_) {
      now_ = [] {
        return std::chrono::system_clock::now();
      };
    }
    if (!transport_) {
      network_ = std::make_unique<Network>();
      transport_ = [network = network_.get()](const Request& request) {
        return network->send(request);
      };
    }
  }

  atl::Result<atl::QuoteSnapshot> quote(const atl::InstrumentId& id) {
    return attempt<atl::QuoteSnapshot>([&] {
      admit(id, false);
      Values values;
      values.text_[Name::SYMBOL] = id.symbol_;
      const auto& call = chosen(spec_->quote_, values);
      const auto http = read(call, values, {});
      const Reply reply(http);
      same_symbol(call, reply.root(), id.symbol_);
      atl::QuoteSnapshot out;
      out.instrument_ = id;
      out.last_price_ = required(call, reply.root(), "price");
      out.volume_ = number(call, reply.root(), "volume");
      atl::TopOfBook top;
      top.bid_price_ = number(call, reply.root(), "bid");
      top.bid_quantity_ = number(call, reply.root(), "bid_quantity");
      top.ask_price_ = number(call, reply.root(), "ask");
      top.ask_quantity_ = number(call, reply.root(), "ask_quantity");
      if (top.bid_price_ || top.ask_price_) {
        out.top_of_book_ = top;
      }
      out.currency_ =
        atl::Currency(find_word(call, "currency") ? required_text(call, reply.root(), "currency") : spec_->currency_);
      out.exchange_time_ = when(call, reply.root());
      out.received_at_ = now_();
      return out;
    });
  }

  atl::Result<atl::BarSeries> bars(const atl::BarQuery& query) {
    return attempt<atl::BarSeries>([&] {
      const auto& listed = spec_->intervals_;
      if (std::find(listed.begin(), listed.end(), query.interval_) == listed.end()) {
        refuse(
          "unsupported_interval",
          spec_->name_ + " gives no " + std::string(atl::bar_interval_name(query.interval_)) + " bars"
        );
      }
      admit(query.instrument_, false);
      if (query.count_ < 1) {
        refuse("invalid_count", "a bar query asks for at least one bar");
      }
      Values values;
      values.text_[Name::SYMBOL] = query.instrument_.symbol_;
      values.text_[Name::INTERVAL] = std::string(atl::bar_interval_name(query.interval_));
      values.text_[Name::COUNT] = std::to_string(query.count_);
      values.text_[Name::ADJUSTED] = query.adjusted_ ? "adjusted" : "unadjusted";
      values.before_ = query.before_;
      values.through_ = query.page_through_;
      values.left_ = query.count_;
      const auto& call = chosen(spec_->bars_, values);
      atl::BarSeries out;
      out.instrument_ = query.instrument_;
      out.interval_ = query.interval_;
      out.stamp_ = call.close_stamp_ ? atl::BarStamp::CLOSE : atl::BarStamp::OPEN;
      out.currency_ = atl::Currency(spec_->currency_);
      out.adjusted_ = query.adjusted_ && !call.never_adjusted_;
      const auto wanted = static_cast<std::size_t>(std::max(query.count_, 0));
      const auto length = atl::bar_interval_length(query.interval_).value_or(std::chrono::hours(24));
      std::optional<std::chrono::system_clock::time_point> older;
      std::optional<std::string> currency;
      const auto latest = query.before_.value_or(now_());
      if (call.max_count_ > 0 && query.count_ > call.max_count_ && !query.page_through_) {
        refuse("invalid_count", spec_->name_ + " gives at most " + std::to_string(call.max_count_) + " bars a request");
      }
      const auto cursor = listing(call, values, [&](const json::value& row) -> std::optional<bool> {
        same_symbol(call, &row, query.instrument_.symbol_);
        if (find_word(call, "currency") != nullptr) {
          // A series has one currency: its first row's.
          const auto stated = required_text(call, &row, "currency");
          if (!currency) {
            currency = stated;
          } else if (*currency != stated) {
            throw std::runtime_error("the bars change currency within one series");
          }
        }
        atl::Bar bar;
        const auto at = when(call, &row);
        if (!at) {
          throw std::runtime_error("a bar has no time");
        }
        if (call.newest_first_ && older && *at >= *older) {
          throw std::runtime_error("the bars are not newest first");
        }
        older = at;
        if (
          call.later_fails_ && sent_before_ && (*at > *sent_before_ || (!call.later_after_ && *at == *sent_before_))
        ) {
          throw std::runtime_error("a bar is at or after the time asked before");
        }
        const auto end = call.close_stamp_ ? *at : *at + length;
        // Walking back in part, a dropped bar counts nothing, as a repeat.
        const auto* paging = call.paging_ ? &*call.paging_ : nullptr;
        const bool walking = paging != nullptr && paging->partial_ && paging->back_;
        if ((call.drop_in_progress_ && end > now_()) || (call.drop_later_ && *at > latest)) {
          return walking ? std::nullopt : std::optional<bool>(false);
        }
        bar.timestamp_ = *at;
        const auto* open = find_word(call, "open");
        const bool may_lack = open != nullptr &&
          (open->optional_ || open->format_ == Format::UNLESS_FIELD || open->format_ == Format::WHEN_FIELD ||
            open->format_ == Format::UNLESS_ZERO);
        bar.open_ = may_lack ? number(call, &row, "open") : required(call, &row, "open");
        bar.high_ = required(call, &row, "high");
        bar.low_ = required(call, &row, "low");
        bar.close_ = required(call, &row, "close");
        bar.volume_ = required(call, &row, "volume");
        bar.traded_value_ = number(call, &row, "traded_value");
        // A bar not older than the last kept is a join's repeat.
        if (walking && !out.bars_.empty() && bar.timestamp_ >= out.bars_.back().timestamp_) {
          return std::nullopt;
        }
        out.bars_.push_back(bar);
        values.left_ = static_cast<long long>(wanted - std::min(out.bars_.size(), wanted));
        return out.bars_.size() >= wanted;
      });
      std::sort(out.bars_.begin(), out.bars_.end(), [](const atl::Bar& lhs, const atl::Bar& rhs) {
        return lhs.timestamp_ < rhs.timestamp_;
      });
      out.bars_.erase(
        std::unique(
          out.bars_.begin(), out.bars_.end(),
          [](const atl::Bar& lhs, const atl::Bar& rhs) {
            return lhs.timestamp_ == rhs.timestamp_;
          }
        ),
        out.bars_.end()
      );
      if (out.bars_.size() > wanted) {
        out.bars_.erase(out.bars_.begin(), out.bars_.end() - static_cast<std::ptrdiff_t>(wanted));
      }
      if (currency) {
        out.currency_ = atl::Currency(*currency);
      }
      const auto oldest = out.bars_.empty() ?
        std::nullopt :
        std::optional<std::string>(atl::format_iso8601_utc(out.bars_.front().timestamp_));
      if (call.paging_ && call.paging_->partial_) {
        // Walking back, a short series resumes from its oldest bar.
        out.next_cursor_ = !call.paging_->back_ ? cursor : out.bars_.size() < wanted ? oldest : std::nullopt;
      }
      if (call.cursor_oldest_ && offered_) {
        out.next_cursor_ = oldest;
      }
      out.received_at_ = now_();
      return out;
    });
  }

  atl::Result<atl::HoldingsSnapshot> holdings() {
    return attempt<atl::HoldingsSnapshot>([&] {
      const auto& call = chosen(spec_->holdings_, {});
      const atl::Currency currency(spec_->currency_);
      atl::HoldingsSnapshot out;
      int pages = 0;
      // The first page's totals, or with `page = "last"` the last page's that states them.
      const auto totals = [&](const json::value* root) {
        if (pages++ > 0 && !call.last_totals_) {
          return;
        }
        std::vector<atl::HoldingsTotals> stated;
        for (const auto& total : call.totals_) {
          std::vector<atl::Decimal64> read;
          for (const auto* path : {&total.purchase_, &total.market_, &total.profit_loss_}) {
            const json::value* value = nullptr;
            if (find(root, *path, value) == Found::VALUE && !value->is_null()) {
              const auto got = number_of(*value);
              if (!got) {
                throw std::runtime_error(*path + " is not a number");
              }
              read.push_back(*got);
            }
          }
          if (read.size() == 3) {
            stated.push_back({atl::Currency(total.currency_), read[0], read[1], read[2]});
          } else if (!read.empty()) {
            throw std::runtime_error("the " + total.currency_ + " totals are read in part");
          }
        }
        if (!stated.empty()) {
          out.totals_ = std::move(stated);
        }
      };
      listing(
        call, {},
        [&](const json::value& row) {
          atl::HoldingPosition position;
          position.instrument_ = row_instrument(call, row);
          const auto currency = row_currency(call, row);
          position.name_ = text(call, &row, "name").value_or("");
          position.quantity_ = required(call, &row, "quantity");
          position.sellable_quantity_ = number(call, &row, "sellable");
          position.average_purchase_price_ = number(call, &row, "average_price").value_or(atl::Decimal64());
          position.last_price_ = number(call, &row, "last_price").value_or(atl::Decimal64());
          position.market_value_ = atl::Money{number(call, &row, "market_value").value_or(atl::Decimal64()), currency};
          position.unrealized_profit_loss_ =
            atl::Money{number(call, &row, "profit_loss").value_or(atl::Decimal64()), currency};
          position.unrealized_return_ = number(call, &row, "return").value_or(atl::Decimal64());
          // Where the reply states no purchase value, it is the average times the quantity.
          auto purchase = number(call, &row, "purchase_value");
          if (!purchase && number(call, &row, "average_price")) {
            purchase = atl::decimal_multiply(position.average_purchase_price_, position.quantity_);
          }
          position.purchase_value_ = atl::Money{purchase.value_or(atl::Decimal64()), currency};
          out.positions_.push_back(std::move(position));
          return false;
        },
        totals
      );
      if (call.whole_holding_) {
        out.sellable_basis_.coverage_ = atl::SellableBasis::Coverage::WHOLE_HOLDING;
      }
      if (find_word(call, "sellable") != nullptr) {
        out.sellable_basis_.resting_ = atl::SellableBasis::RestingTreatment::DEDUCT;
      }
      out.received_at_ = now_();
      return out;
    });
  }

  atl::Result<atl::Instrument> instrument(const atl::InstrumentId& id) {
    return attempt<atl::Instrument>([&] {
      admit(id, false);
      Values values;
      values.text_[Name::SYMBOL] = id.symbol_;
      const auto& call = chosen(spec_->instrument_, {});
      const auto http = read(call, values, {});
      const Reply reply(http);
      auto worst = Held::YES;
      for (const auto& require : call.fields_) {
        worst = std::max(worst, held(require, reply.root(), id.symbol_, {}));
      }
      if (worst == Held::VALUE) {
        refuse("instrument_not_listed", id.symbol_ + " is not listed and tradable at " + spec_->name_);
      }
      if (worst != Held::YES) {
        auto error = atl::adapter::local_refusal(
          worst == Held::SYMBOL ? "instrument_mismatch" : "instrument_unreadable",
          spec_->name_ + "'s instrument reply for " + id.symbol_ + " names another symbol or leaves out a field"
        );
        error.category_ = atl::ErrorCategory::PROTOCOL;
        throw Failure{std::move(error)};
      }
      same_symbol(call, reply.root(), id.symbol_);
      atl::Instrument out;
      out.id_ = id;
      out.name_ = text(call, reply.root(), "name").value_or(id.symbol_);
      out.english_name_ = text(call, reply.root(), "english_name").value_or("");
      out.isin_ = text(call, reply.root(), "isin").value_or("");
      // A segment code its table lacks keeps its own text.
      auto segment = stated(call, reply.root(), "segment");
      if (segment && segment->empty()) {
        segment = text(call, reply.root(), "segment");
      }
      out.segment_ = atl::market_segment(segment.value_or(""));
      out.type_ = security_type_of(stated(call, reply.root(), "security_type").value_or(""));
      out.status_ = listing_of(stated(call, reply.root(), "listing").value_or(""));
      out.currency_ = atl::Currency(spec_->currency_);
      out.lot_size_ = number(call, reply.root(), "lot");
      if (!out.lot_size_ && !spec_->lot_.empty()) {
        out.lot_size_ = atl::Decimal64::parse(spec_->lot_);
      }
      if (const auto tick = number(call, reply.root(), "tick")) {
        out.price_rule_.kind_ = atl::PriceRule::Kind::STATED;
        out.price_rule_.bands_.push_back({atl::Decimal64(), *tick});
        out.price_rule_.source_ = spec_->name_ + "'s instrument reply";
      } else if (const auto rule = price_rule(out.type_)) {
        out.price_rule_ = *rule;
      }
      return out;
    });
  }

  atl::Result<atl::BuyingPower> buying_power(const atl::Currency& currency) {
    return attempt<atl::BuyingPower>([&] {
      if (!spec_->buying_power_) {
        refuse("buying_power_unsupported", spec_->name_ + " gives no buying power");
      }
      const auto& call = chosen(*spec_->buying_power_, {});
      const bool stated = find_word(call, "currency") != nullptr;
      const auto priced = call.currencies_.empty() ? std::vector<std::string>{spec_->currency_} : call.currencies_;
      if (std::find(priced.begin(), priced.end(), currency.str()) == priced.end()) {
        refuse("unsupported_currency", spec_->name_ + " does not give buying power in " + currency.str());
      }
      Values values;
      values.text_[Name::CURRENCY] = currency.str();
      const auto http = read(call, values, {});
      const Reply reply(http);
      try {
        const auto in = stated ? required_text(call, reply.root(), "currency") : currency.str();
        return atl::BuyingPower{atl::Money{required(call, reply.root(), "cash"), atl::Currency(in)}, now_()};
      } catch (const Unmatched&) {
        if (call.no_match_ != NoMatch::ZERO) {
          throw;
        }
        return atl::BuyingPower{atl::Money{atl::Decimal64(), currency}, now_()};
      }
    });
  }

  atl::Result<std::string> place(const atl::OrderRequest& order) {
    return attempt<std::string>([&] {
      admit(order.instrument_, true);
      Values values = order_values(order);
      const auto& call = chosen(spec_->place_, values);
      values.text_[Name::QUANTITY] = order.quantity_.str();
      if (order.type_ == atl::OrderType::LIMIT) {
        if (!order.price_) {
          refuse("missing_price", "a limit order needs its price");
        }
        if (atl::decimal_normalized(*order.price_).coefficient() <= 0) {
          refuse("invalid_price", "a limit price is above zero");
        }
        values.text_[Name::PRICE] = order.price_->str();
      } else if (order.price_) {
        refuse("invalid_price", "a market order carries no price");
      }
      check_placement(call, order, values);
      check_order(call, order, values);
      build(call, values, {}, true);
      for (const auto& before : spec_->before_) {
        if (before.side_.empty() || before.side_ == values.side_) {
          ahead(before, order, values);
        }
      }
      const auto http = write(call, values);
      const Reply reply(http);
      echoed(call, values, reply);
      std::vector<std::string> parts;
      for (const auto& part : spec_->parts_) {
        std::optional<std::string> written;
        if (find_word(call, part) != nullptr) {
          written = text(call, reply.root(), part);
        } else if (part == "symbol") {
          written = order.instrument_.symbol_;
        }
        parts.push_back(written.value_or(""));
      }
      const auto reference = compose(parts);
      if (!reference) {
        throw Failure{unknown("place: the reply carries no order reference; the outcome is unknown", reply.status())};
      }
      return *reference;
    });
  }

  std::optional<atl::BrokerError> cancel(const std::string& reference, const atl::OrderRequest& placed) {
    auto done = attempt<bool>([&] {
      Values values = order_values(placed);
      const auto parts = split(reference);
      for (std::size_t index = 0; index < parts.size(); ++index) {
        const auto& part = spec_->parts_[index];
        values.text_[part_name(part)] = parts[index];
      }
      if (placed.type_ == atl::OrderType::LIMIT && placed.price_) {
        values.text_[Name::PRICE] = placed.price_->str();
      }
      values.text_[Name::QUANTITY] = placed.quantity_.str();
      const auto& call = chosen(spec_->cancel_, values);
      const auto http = write(call, values);
      const Reply reply(http);
      echoed(call, values, reply);
      for (const auto& word : call.response_) {
        const auto written = reply.root() == nullptr ? std::nullopt : text(call, reply.root(), word.word_);
        if (!written || written->empty()) {
          throw Failure{unknown("cancel: the reply has no " + word.word_ + "; the outcome is unknown", reply.status())};
        }
      }
      return true;
    });
    return done ? std::nullopt : std::optional<atl::BrokerError>(std::move(done.error()));
  }

  /** Fails when the reply does not repeat what was sent: the outcome is then unknown. */
  void echoed(const Call& call, const Values& values, const Reply& reply) const {
    for (const auto& echo : call.echo_) {
      std::optional<std::string> sent;
      for (const auto& field : call.request_) {
        const auto* one = field.name_ == echo.field_ ? pick(field.value_, env_, values.side_, values.type_) : nullptr;
        if (one != nullptr) {
          sent = render(*one, values, field.name_, false);
        }
      }
      const json::value* value = nullptr;
      const auto found = find(reply.root(), echo.path_, value);
      bool same = !sent && (!echo.absent_ || found == Found::ABSENT);
      if (sent && found == Found::VALUE) {
        const auto written = text_of(*value);
        same = written == sent;
        try {
          const auto number = number_of(*value);
          same = same || (number && atl::decimal_normalized(*number) == atl::Decimal64::parse(*sent));
        } catch (const std::exception&) {
        }
      }
      if (!same) {
        auto error = unknown(call.name_ + ": the reply's " + echo.path_ + " is not what was sent; read it back");
        error.broker_code_ = "mismatched_reply";
        throw Failure{std::move(error)};
      }
    }
  }

  atl::Result<std::vector<atl::OrderSnapshot>> working_orders() {
    return orders(spec_->working_orders_, {});
  }

  atl::Result<std::vector<atl::OrderSnapshot>> order_history(const atl::Date& start, const atl::Date& end) {
    Values values;
    values.from_ = start;
    values.to_ = end;
    const auto& call = chosen(spec_->order_history_, values);
    if (
      call.max_days_ > 0 &&
      days_from_civil(end.year_, end.month_, end.day_) - days_from_civil(start.year_, start.month_, start.day_) >=
        call.max_days_
    ) {
      return atl::Result<std::vector<atl::OrderSnapshot>>(atl::adapter::local_refusal(
        "invalid_range", spec_->name_ + "'s order history covers at most " + std::to_string(call.max_days_) + " dates"
      ));
    }
    return orders(spec_->order_history_, values);
  }

  atl::Result<atl::TradingCalendar> calendar(
    atl::Country country, const std::optional<atl::Date>& from, const atl::adapter::HoldCheck& check
  ) {
    return attempt<atl::TradingCalendar>([&] {
      const auto& asked = *spec_->calendar_;
      if (country != spec_->country_) {
        refuse("market_unsupported", spec_->name_ + "'s calendar is its own market's");
      }
      if (from && !atl::is_valid_date(*from)) {
        refuse("invalid_date", spec_->name_ + "'s calendar takes a valid date");
      }
      const auto today = local_date(now_(), offset(now_()));
      const auto& day_of = from ? *from : today;
      const auto first = days_from_civil(day_of.year_, day_of.month_, day_of.day_) - (from ? 0 : asked.earlier_);
      const auto last = first + asked.covers_ - 1;
      atl::TradingCalendar out;
      out.country_ = country;
      out.received_at_ = now_();
      if (asked.always_) {
        for (auto day = first; day <= last; ++day) {
          atl::TradingDay open{atl::date_from_epoch_days(day), true};
          open.regular_ = atl::SessionHours{midnight(open.date_), midnight(atl::date_from_epoch_days(day + 1))};
          out.days_.push_back(open);
        }
        return out;
      }
      Values values;
      values.from_ = atl::date_from_epoch_days(first);
      if (asked.covers_ > 0) {
        values.to_ = atl::date_from_epoch_days(last);
      }
      if (asked.reuse_ && kept_ && kept_->is_trading_day(*values.from_).has_value()) {
        return *kept_;
      }
      if (auto held = check()) {
        throw Failure{std::move(*held)};
      }
      const auto& call = chosen(asked.call_, values);
      const auto take = [&](const json::value& row, bool read) {
        const auto* word = find_word(call, "date");
        const json::value* value = nullptr;
        std::optional<atl::Date> date;
        if (row.is_object() && find(&row, word->path_, value) == Found::VALUE) {
          try {
            date = parse_time(text_of(*value).value_or(""), word->format_, word->pattern_).date_;
          } catch (const std::exception&) {
          }
        }
        if (!date || !atl::is_valid_date(*date)) {
          ++out.unreadable_days_;
          return;
        }
        const auto day = days_from_civil(date->year_, date->month_, date->day_);
        if (asked.covers_ > 0 && (day < first || day > last)) {
          throw std::runtime_error("the calendar lists a date outside the days asked");
        }
        atl::TradingDay entry{*date, true};
        if (read && !row_holds(call, asked.open_, row)) {
          if (!row_holds(call, asked.closed_, row)) {
            throw std::runtime_error("a calendar row is neither open nor closed");
          }
          entry.open_ = false;
        }
        if (entry.open_) {
          entry.regular_ = hours(call, row, *date, "opens_at", "closes_at");
          const auto span =
            entry.regular_ ? hours(call, row, *date, "extended_opens_at", "extended_closes_at") : std::nullopt;
          if (span && span->opens_at_ <= entry.regular_->opens_at_ && entry.regular_->closes_at_ <= span->closes_at_) {
            entry.extended_ = span;
          }
        }
        out.days_.push_back(entry);
      };
      if (asked.days_.empty()) {
        listing(call, values, [&](const json::value& row) {
          take(row, !asked.unlisted_);
          return std::optional<bool>(false);
        });
      } else {
        const auto http = read(call, values, {});
        const Reply reply(http);
        const json::value* parent = nullptr;
        if (find(reply.root(), asked.parent_, parent) != Found::VALUE || !parent->is_object()) {
          throw std::runtime_error("the calendar's days are not in an object");
        }
        for (const auto& [path, read_status] : asked.days_) {
          const json::value* day = nullptr;
          if (find(reply.root(), path, day) == Found::VALUE && day->is_object()) {
            take(*day, read_status);
          }
        }
      }
      const auto earlier = [](const atl::TradingDay& a, const atl::TradingDay& b) {
        return a.date_ < b.date_;
      };
      std::sort(out.days_.begin(), out.days_.end(), earlier);
      for (std::size_t index = 1; index < out.days_.size(); ++index) {
        if (out.days_[index].date_ == out.days_[index - 1].date_) {
          throw std::runtime_error("the calendar lists a date twice");
        }
      }
      // With a row lost, an unlisted date may be open: it stays uncovered.
      if (asked.unlisted_ && out.unreadable_days_ == 0) {
        for (auto day = first; day <= last; ++day) {
          const auto date = atl::date_from_epoch_days(day);
          if (!out.is_trading_day(date)) {
            out.days_.push_back(atl::TradingDay{date, false});
          }
        }
        std::sort(out.days_.begin(), out.days_.end(), earlier);
      }
      if (asked.reuse_) {
        kept_ = out;
      }
      return out;
    });
  }

private:
  template <class T, class Make>
  atl::Result<T> attempt(Make make) {
    try {
      return atl::Result<T>(make());
    } catch (const Failure& failure) {
      return atl::Result<T>(failure.error_);
    } catch (const std::exception& raised) {
      return atl::Result<T>(unknown(std::string("unreadable reply: ") + raised.what()));
    }
  }

  /** Whether a symbol has the market's shape. */
  bool well_formed(std::string_view symbol) const {
    if (!spec_->symbol_) {
      return true;
    }
    const auto& shape = *spec_->symbol_;
    const auto ends = shape.prefix_.size() + shape.suffix_.size();
    if (
      symbol.size() < ends || symbol.substr(0, shape.prefix_.size()) != shape.prefix_ ||
      symbol.substr(symbol.size() - shape.suffix_.size()) != shape.suffix_
    ) {
      return false;
    }
    const auto stem = symbol.substr(shape.prefix_.size(), symbol.size() - ends);
    return stem.size() >= shape.low_ && stem.size() <= shape.high_ &&
      (shape.characters_.empty() || stem.find_first_not_of(shape.characters_) == std::string_view::npos);
  }

  /** Refuses an instrument of another country or shape, and of another venue on an order or where the market names none. */
  void admit(const atl::InstrumentId& id, bool order) const {
    const bool venue = order || spec_->venue_ == atl::Venue::UNSPECIFIED;
    if (id.country_ != spec_->country_ || (venue && id.venue_ != spec_->venue_) || !well_formed(id.symbol_)) {
      refuse("instrument_unsupported", spec_->name_ + " does not take the instrument `" + id.symbol_ + "`");
    }
  }

  /** The price rule the spec states, or none. */
  std::optional<atl::PriceRule> price_rule(atl::SecurityType type = atl::SecurityType::STOCK) const {
    if (spec_->price_rule_ == "krx") {
      return atl::krx::price_rule_for(type);
    }
    if (spec_->price_rule_ == "us equity") {
      return atl::us::equity_price_rule();
    }
    if (spec_->bands_.empty()) {
      return std::nullopt;
    }
    atl::PriceRule rule;
    rule.kind_ = atl::PriceRule::Kind::STATED;
    rule.source_ = spec_->name_ + "'s spec";
    for (const auto& [from, tick] : spec_->bands_) {
      rule.bands_.push_back({atl::Decimal64::parse(from), atl::Decimal64::parse(tick)});
    }
    return rule;
  }

  atl::InstrumentId instrument_of(std::string symbol) const {
    return atl::InstrumentId{spec_->country_, spec_->venue_, std::move(symbol)};
  }

  /**
   * A row's instrument, of the row's own country where it reads one, or its currency's in `countries`, with no
   * venue where that is another.
   */
  atl::InstrumentId row_instrument(const Call& call, const json::value& row) const {
    auto id = instrument_of(required_text(call, &row, "symbol"));
    auto country = text(call, &row, "country");
    if (const auto currency = text(call, &row, "currency"); !country && currency) {
      if (const auto by = spec_->countries_.find(*currency); by != spec_->countries_.end()) {
        country = by->second;
      }
    }
    if (country) {
      if (*country != "KR" && *country != "US") {
        throw std::runtime_error("a row's country is " + *country + ", not KR or US");
      }
      const auto own = *country == "KR" ? atl::Country::KR : atl::Country::US;
      if (own != id.country_) {
        id = atl::InstrumentId{own, atl::Venue::UNSPECIFIED, id.symbol_};
      }
    }
    return id;
  }

  atl::Currency row_currency(const Call& call, const json::value& row) const {
    return atl::Currency(text(call, &row, "currency").value_or(spec_->currency_));
  }

  /** A word through its table, or the call's constant where the reply reads none. */
  std::optional<std::string> stated(const Call& call, const json::value* root, std::string_view kind) const {
    auto got = root == nullptr ? std::nullopt : word(call, *root, kind);
    const auto constant = call.constants_.find(std::string(kind));
    return got || constant == call.constants_.end() ? got : std::optional<std::string>(constant->second);
  }

  /** An instant word, in its format. */
  std::optional<std::chrono::system_clock::time_point> at(
    const Call& call, const json::value* root, std::string_view word
  ) const {
    const auto* found = find_word(call, word);
    const auto written = found == nullptr ? std::nullopt : text(call, root, word);
    if (!written || written->empty()) {
      return std::nullopt;
    }
    return moment(parse_time(*written, found->format_, found->pattern_), true);
  }

  Values order_values(const atl::OrderRequest& order) const {
    Values values;
    values.side_ = word_of(order.side_);
    values.type_ = word_of(order.type_);
    values.text_[Name::SYMBOL] = order.instrument_.symbol_;
    values.text_[Name::SIDE] = values.side_;
    values.text_[Name::ORDER_TYPE] = word_of(order.type_);
    values.text_[Name::TIME_IN_FORCE] = word_of(order.time_in_force_);
    values.text_[Name::VENUE] = std::string(atl::venue_name(order.venue_));
    if (order.confirm_high_value_) {
      values.text_[Name::CONFIRM_HIGH_VALUE] = "true";
    }
    return values;
  }

  const Table* table(const std::string& field) const {
    for (const auto& one : spec_->tables_) {
      if (one.field_ == field) {
        return &one;
      }
    }
    return nullptr;
  }

  /** The words a placement sends, each mapped and in a field it sends, or a refusal before sending. */
  void check_placement(const Call& call, const atl::OrderRequest& order, const Values& values) const {
    // An instruction no word sends is refused, never dropped.
    if (order.trigger_price_) {
      refuse("invalid_trigger_price", spec_->name_ + " sends no trigger price");
    }
    if (order.client_order_id_) {
      refuse("client_order_id_unsupported", spec_->name_ + " sends no client order id");
    }
    if (order.notional_) {
      refuse("unsupported_notional", spec_->name_ + " sends orders sized by quantity only");
    }
    if (order.session_ != atl::OrderSession::REGULAR) {
      refuse("session_unsupported", spec_->name_ + " sends regular-session orders only");
    }
    const auto& side = values.side_;
    bool sided = false;
    bool typed = false;
    bool lasting = false;
    const auto unsupported = [&](const std::string& what) {
      refuse("order_unsupported", spec_->name_ + " does not take " + what);
    };
    if (const auto* path = picked(call.path_, env_, side, values.type_)) {
      sided = !path->side_.empty();
    }
    for (const auto* fields : {&call.request_, &call.headers_}) {
      for (const auto& field : *fields) {
        const auto* one = picked(field.value_, env_, side, values.type_);
        if (one == nullptr) {
          continue;
        }
        const auto* sent = &one->value_;
        for (const auto& piece : *sent) {
          if (!piece.value_) {
            continue;
          }
          std::string word;
          const auto* codes = table(field.name_);
          if (piece.name_ == Name::SIDE) {
            sided = true;
            word = side;
          } else if (piece.name_ == Name::ORDER_TYPE) {
            typed = true;
            word = sent_word(codes, piece.name_, word_of(order.type_), values);
            lasting = lasting || word != word_of(order.type_);
          } else if (piece.name_ == Name::TIME_IN_FORCE) {
            lasting = true;
            word = word_of(order.time_in_force_);
          } else {
            continue;
          }
          const bool omitted = codes != nullptr && std::count(codes->omit_.begin(), codes->omit_.end(), word) > 0;
          if (codes != nullptr && !omitted && !code_of(*codes, word)) {
            unsupported(word + " for " + side + " orders");
          }
          if (!omitted && !render(*sent, values, field.name_, true)) {
            unsupported(word + " for " + side + " orders here: `" + field.name_ + "` is left out");
          }
        }
        sided = sided || (!one->side_.empty() && render(*sent, values, field.name_, true));
      }
    }
    if (!sided) {
      unsupported("an order: the spec does not say its side");
    }
    if (!typed && order.type_ != atl::OrderType::LIMIT) {
      unsupported(word_of(order.type_) + " orders: the spec sends no order type");
    }
    if (!lasting && order.time_in_force_ != atl::TimeInForce::DAY) {
      unsupported(word_of(order.time_in_force_) + " orders: the spec sends no time in force");
    }
  }

  /** The quantity and price a placement states, and its words, against the spec's limits; a refusal before sending. */
  void check_order(const Call& call, const atl::OrderRequest& order, const Values& values) const {
    const auto quantity = atl::decimal_normalized(order.quantity_);
    const auto scale = [&](const atl::Decimal64& written) {
      return call.exact_decimals_ ? written.scale() : atl::decimal_normalized(written).scale();
    };
    if (
      quantity.coefficient() <= 0 || (call.quantity_decimals_ >= 0 && scale(order.quantity_) > call.quantity_decimals_)
    ) {
      refuse("invalid_quantity", spec_->name_ + " does not take the quantity " + order.quantity_.str());
    }
    if (order.price_) {
      const auto price = atl::decimal_normalized(*order.price_);
      if (call.price_decimals_ >= 0 && scale(*order.price_) > call.price_decimals_) {
        refuse("invalid_price", spec_->name_ + " does not take the price " + order.price_->str());
      }
      const auto rule = call.on_tick_ ? price_rule() : std::nullopt;
      const auto on = rule ? rule->on_tick(price) : std::nullopt;
      if (rule && (!on || !*on)) {
        refuse("off_tick", order.price_->str() + " is not on " + spec_->name_ + "'s price grid");
      }
      const auto total = atl::decimal_multiply(price, quantity);
      if (
        !total || (!call.least_total_.empty() && atl::decimal_less(*total, atl::Decimal64::parse(call.least_total_))) ||
        (!call.most_total_.empty() && atl::decimal_less(atl::Decimal64::parse(call.most_total_), *total))
      ) {
        refuse(
          "order_total_out_of_range",
          spec_->name_ + " takes an order total of " + call.least_total_ + " to " + call.most_total_
        );
      }
    }
    const bool routed = std::any_of(call.request_.begin(), call.request_.end(), [](const Field& field) {
      return std::any_of(field.value_.begin(), field.value_.end(), [](const auto& one) {
        return std::any_of(one.value_.begin(), one.value_.end(), [](const Piece& piece) {
          return piece.value_ && piece.name_ == Name::VENUE;
        });
      });
    });
    if (order.venue_ != atl::Venue::UNSPECIFIED && !routed) {
      refuse("venue_unsupported", spec_->name_ + " takes no venue: leave it unspecified");
    }
    const std::vector<std::string> words{
      values.side_, values.type_, word_of(order.time_in_force_), std::string(atl::venue_name(order.venue_))
    };
    const auto* refused = pick(call.refuse_, env_, "");
    for (const auto& entry : refused == nullptr ? std::vector<std::string>{} : *refused) {
      bool all = true;
      for (std::size_t from = 0; from <= entry.size();) {
        const auto to = std::min(entry.find(' ', from), entry.size());
        all = all && std::count(words.begin(), words.end(), entry.substr(from, to - from)) > 0;
        from = to + 1;
      }
      if (all) {
        refuse("order_unsupported", spec_->name_ + " does not take a " + entry + " order here");
      }
    }
  }

  /** How a reply holds a require, the worst last: an unreadable field is missing, empty or of another kind. */
  enum class Held { YES, VALUE, UNREADABLE, SYMBOL };

  static Held held(
    const Require& require, const json::value* root, const std::string& symbol, const atl::Decimal64& quantity
  ) {
    const bool named = std::count(require.texts_.begin(), require.texts_.end(), "{symbol}") > 0;
    const json::value* value = nullptr;
    const auto found = find(root, require.path_, value, [&](std::string_view) {
      return std::optional<std::string>(symbol);
    });
    if (found != Found::VALUE) {
      return named ? Held::SYMBOL : Held::UNREADABLE;
    }
    if (require.at_least_) {
      const auto number = number_of(*value);
      return number && !atl::decimal_less(*number, quantity) ? Held::YES : Held::VALUE;
    }
    const auto written = text_of(*value);
    const bool is_number = value->is_int64() || value->is_uint64();
    const bool is_text = value->is_string() && written && !written->empty();
    const bool kind = written && (require.kind_ == 'b' ? value->is_bool() : require.kind_ == 'n' ? is_number : is_text);
    for (const auto& text : require.texts_) {
      if (kind && *written == (text == "{symbol}" ? symbol : text)) {
        return Held::YES;
      }
    }
    return named ? Held::SYMBOL : kind ? Held::VALUE : Held::UNREADABLE;
  }

  /** A read before placing: any failure is a refusal, since the order was not sent. */
  void ahead(const Before& before, const atl::OrderRequest& order, const Values& values) {
    std::optional<atl::network::HttpResponse> http;
    try {
      http = read(before.call_, values, {});
    } catch (const Failure& failure) {
      auto error = failure.error_;
      if (!before.missing_.empty() && error.http_status_ == 404) {
        refuse(before.missing_, before.name_ + ": " + spec_->name_ + " has none for " + order.instrument_.symbol_);
      }
      error.reached_broker_ = false;
      error.message_ = before.name_ + " could not be read before the order, so it was not sent: " + error.message_;
      throw Failure{std::move(error)};
    }
    const Reply reply(*http);
    for (const auto& require : before.require_) {
      if (held(require, reply.root(), order.instrument_.symbol_, order.quantity_) != Held::YES) {
        auto error = atl::adapter::local_refusal(
          before.name_ + "_refused",
          before.name_ + ": " + require.path_ + " does not allow the order, so it was not sent"
        );
        if (before.cancelled_) {
          error.category_ = atl::ErrorCategory::CANCELLED;
        }
        throw Failure{std::move(error)};
      }
    }
  }

  /** The word a value is sent as: an order type with its time in force where the table pairs them. */
  static std::string sent_word(const Table* codes, Name name, const std::string& got, const Values& values) {
    if (codes == nullptr || name != Name::ORDER_TYPE) {
      return got;
    }
    const auto lasting = values.text_.find(Name::TIME_IN_FORCE);
    for (const auto& [code, named] : codes->codes_) {
      if (named.rfind(got + " ", 0) == 0 && lasting_of(named) != atl::TimeInForce::UNKNOWN) {
        return got + " " + (lasting == values.text_.end() ? "" : lasting->second);
      }
    }
    return got;
  }

  static std::optional<std::string> code_of(const Table& codes, const std::string& word) {
    for (const auto& [code, named] : codes.codes_) {
      if (named == word) {
        return code;
      }
    }
    return std::nullopt;
  }

  /** A template's text, or none when an absent `?` value leaves it out. */
  std::optional<std::string> render(
    const Template& pieces, const Values& values, const std::string& field, bool dry
  ) const {
    std::string out;
    for (const auto& piece : pieces) {
      if (!piece.value_) {
        out += piece.text_;
        continue;
      }
      std::optional<std::string> got;
      switch (piece.name_) {
        case Name::LOGIN:
        case Name::OPTION: {
          const auto& from = piece.name_ == Name::LOGIN ? settings_.login_ : settings_.options_;
          const auto found = from.find(piece.arg_);
          got = found == from.end() ? std::nullopt : found->second;
          const auto digits = piece.name_ == Name::LOGIN ? spec_->digits_.find(piece.arg_) : spec_->digits_.end();
          if (
            got && digits != spec_->digits_.end() &&
            (got->size() != digits->second || got->find_first_not_of("0123456789") != std::string::npos)
          ) {
            refuse("invalid_login", "`" + piece.arg_ + "` is " + std::to_string(digits->second) + " digits");
          }
          break;
        }
        case Name::TOKEN:
          got = dry ? std::optional<std::string>("") : token_;
          break;
        case Name::NOW:
        case Name::BEFORE: {
          std::optional<std::chrono::system_clock::time_point> at = piece.name_ == Name::NOW ? now_() : values.before_;
          if (!at && piece.absent_ == Absent::NOW) {
            at = now_();
          } else if (!at && piece.absent_ == Absent::TODAY) {
            at = midnight(local_date(now_(), offset(now_())));
          }
          if (at) {
            *at += std::chrono::milliseconds(piece.offset_);
            got = format_time(*at, piece.format_, piece.pattern_, offset(*at));
          }
          // The latest instant sent for `before` bounds the page.
          if (piece.name_ == Name::BEFORE && got && !dry) {
            const auto sent = moment(parse_time(*got, piece.format_, piece.pattern_), true);
            if (sent && (!sent_before_ || *sent > *sent_before_)) {
              sent_before_ = sent;
            }
          }
          break;
        }
        case Name::FROM:
        case Name::TO: {
          const auto& date = piece.name_ == Name::FROM ? values.from_ : values.to_;
          if (date && piece.edge_ != Edge::NONE) {
            const auto at = midnight(*date) + std::chrono::hours(piece.edge_ == Edge::END ? 24 : 0) +
              std::chrono::milliseconds(piece.offset_);
            got = format_time(at, piece.format_, piece.pattern_, offset(at));
          } else if (date) {
            got = format_date(*date, piece.pattern_);
          }
          break;
        }
        default: {
          const auto found = values.text_.find(piece.name_);
          if (found != values.text_.end()) {
            got = found->second;
          }
        }
      }
      if (got && piece.name_ == Name::COUNT) {
        const auto count = (piece.edge_ == Edge::LEFT ? values.left_ : std::stoll(*got)) + piece.offset_;
        got = std::to_string(piece.cap_ > 0 ? std::min(count, piece.cap_) : count);
      }
      if (
        piece.name_ == Name::VENUE && piece.absent_ == Absent::OMIT &&
        got == std::string(atl::venue_name(atl::Venue::UNSPECIFIED))
      ) {
        got.reset();
      }
      const bool word = piece.name_ == Name::SIDE || piece.name_ == Name::ORDER_TYPE ||
        piece.name_ == Name::TIME_IN_FORCE || piece.name_ == Name::VENUE || piece.name_ == Name::INTERVAL ||
        piece.name_ == Name::ADJUSTED;
      if (got && word) {
        if (const auto* codes = table(field)) {
          got = sent_word(codes, piece.name_, *got, values);
          if (std::count(codes->omit_.begin(), codes->omit_.end(), *got) > 0) {
            return std::nullopt;
          }
          auto code = code_of(*codes, *got);
          if (!code) {
            refuse("unmapped_value", "`" + field + "` has no code for `" + *got + "`");
          }
          got = std::move(code);
        }
      }
      if (!got) {
        if (piece.absent_ == Absent::OMIT) {
          return std::nullopt;
        }
        if (piece.absent_ == Absent::REQUIRED) {
          refuse("missing_value", "`" + field + "` has no value to send");
        }
        got = piece.otherwise_;
      }
      out += *got;
    }
    return out;
  }

  std::string origin(const Call& call, std::string& base) const {
    for (const auto& host : spec_->hosts_) {
      if (host.name_ != call.host_) {
        continue;
      }
      if (const auto* url = pick(host.urls_, env_, "")) {
        const auto scheme = url->find("://");
        const auto slash = url->find('/', scheme + 3);
        base = slash == std::string::npos ? "" : url->substr(slash);
        while (!base.empty() && base.back() == '/') {
          base.pop_back();
        }
        return slash == std::string::npos ? *url : url->substr(0, slash);
      }
    }
    refuse("no_host", call.name_ + " has no host on " + env_);
  }

  /** The request a call sends, with a page's extra fields; `dry` checks it before there is a token. */
  Request build(
    const Call& call, const Values& values, const std::vector<std::pair<std::string, std::string>>& extra,
    bool dry = false
  ) const {
    if (!dry) {
      sent_before_.reset();
    }
    Request request;
    request.method_ = call.method_;
    std::string base;
    request.origin_ = origin(call, base);
    const auto* path = pick(call.path_, env_, values.side_, values.type_);
    if (path == nullptr) {
      refuse("no_path", call.name_ + " has no path here");
    }
    std::vector<std::string> in_path;
    request.target_ = base;
    for (const auto& segment : *path) {
      if (!segment.field_) {
        request.target_ += segment.text_;
        continue;
      }
      std::optional<std::string> sent;
      for (const auto& field : call.request_) {
        if (field.name_ == segment.text_) {
          if (const auto* one = pick(field.value_, env_, values.side_, values.type_)) {
            sent = render(*one, values, field.name_, dry);
          }
        }
      }
      if (!sent || sent->empty() || *sent == "." || *sent == "..") {
        refuse("invalid_path_value", call.name_ + ": `" + segment.text_ + "` is not a path segment");
      }
      request.target_ += encode(*sent);
      in_path.push_back(segment.text_);
    }
    std::vector<std::pair<std::string, std::string>> fields;
    std::vector<std::string> booleans;
    for (const auto& field : call.request_) {
      if (std::find(in_path.begin(), in_path.end(), field.name_) != in_path.end()) {
        continue;
      }
      if (const auto* one = pick(field.value_, env_, values.side_, values.type_)) {
        if (one->size() == 1 && one->front().value_ && one->front().name_ == Name::CONFIRM_HIGH_VALUE) {
          booleans.push_back(field.name_);
        }
        if (auto sent = render(*one, values, field.name_, dry)) {
          fields.emplace_back(field.name_, std::move(*sent));
        }
      }
    }
    const bool token = spec_->token_ && call.name_ == spec_->token_->name_;
    for (const auto* headers : {&spec_->headers_, &call.headers_}) {
      if (token && headers == &spec_->headers_) {
        continue;
      }
      for (const auto& field : *headers) {
        if (const auto* one = pick(field.value_, env_, values.side_, values.type_)) {
          if (auto sent = render(*one, values, field.name_, dry)) {
            request.headers_.emplace_back(field.name_, std::move(*sent));
          }
        }
      }
    }
    for (const auto& [name, sent] : extra) {
      const bool header = name.rfind("headers.", 0) == 0;
      auto& into = header ? request.headers_ : fields;
      const auto key = header ? name.substr(8) : name;
      const auto same = std::find_if(into.begin(), into.end(), [&](const auto& one) {
        return header ? boost::beast::iequals(one.first, key) : one.first == key;
      });
      if (same == into.end()) {
        into.emplace_back(key, sent);
      } else {
        same->second = sent;
      }
    }
    for (const auto& [name, sent] : request.headers_) {
      if (sent.find_first_of("\r\n") != std::string::npos || name.find_first_of("\r\n:") != std::string::npos) {
        refuse("invalid_header", call.name_ + ": header `" + name + "` holds a line break");
      }
    }
    const auto* signing = spec_->signing_ && !call.unsigned_ && !dry ? &*spec_->signing_ : nullptr;
    std::string key;
    if (signing != nullptr) {
      const auto rendered = render(signing->key_, values, "", false);
      if (!rendered || rendered->empty()) {
        unsigned_request("the signing key is missing");
      }
      key = *rendered;
    }
    if (signing != nullptr && signing->jwt_) {
      std::string plain;
      for (const auto& [name, sent] : fields) {
        plain += (plain.empty() ? "" : "&") + name + "=" + sent;
      }
      const auto access = render(signing->access_, values, "", false).value_or("");
      request.headers_.emplace_back("Authorization", "Bearer " + jwt_hs512(key, access, plain));
    }
    if (call.body_ == Body::JSON) {
      json::object body;
      for (const auto& [name, sent] : fields) {
        if (auto* same = body.if_contains(name)) {
          if (!same->is_array()) {
            *same = json::array{*same};
          }
          same->as_array().emplace_back(sent);
        } else if (std::find(booleans.begin(), booleans.end(), name) != booleans.end()) {
          body[name] = sent == "true";
        } else {
          body[name] = sent;
        }
      }
      request.body_ = json::serialize(body);
      request.headers_.emplace_back("Content-Type", "application/json");
      return request;
    }
    std::string query;
    for (const auto& [name, sent] : fields) {
      query += (query.empty() ? "" : "&") + encode(name, true) + "=" + encode(sent);
    }
    if (signing != nullptr && !signing->jwt_) {
      query += (query.empty() ? "" : "&") + std::string("signature=") + encode(ed25519(key, query));
    }
    if (call.body_ == Body::FORM) {
      request.body_ = query;
      request.headers_.emplace_back("Content-Type", "application/x-www-form-urlencoded");
    } else if (!query.empty()) {
      request.target_ += "?" + query;
    }
    return request;
  }

  bool holds(const Pred& pred, const Reply& reply) const {
    for (const auto& cond : pred) {
      bool any = false;
      std::optional<std::string> written;
      bool string = true;
      if (!cond.status_ && cond.path_.empty()) {
        // A condition with no path is on the body: `empty` where it has no bytes, `any` always.
        written = reply.http_.body().empty() ? "empty" : "";
      } else if (cond.code_) {
        written = code_of(reply, &string);
      } else if (!cond.status_) {
        written = reply.text(cond.path_);
        string = reply.string(cond.path_);
      }
      for (const auto& lit : cond.lits_) {
        if (!lit.env_.empty() && lit.env_ != env_) {
          continue;
        }
        if (!lit.is_.empty()) {
          any = any || kind_holds(lit.is_, reply.root(), cond.path_);
          continue;
        }
        const bool body = !cond.status_ && cond.path_.empty() && lit.text_ == "any";
        const bool in_range = reply.status() >= lit.low_ && reply.status() <= lit.high_;
        const bool equal = written && *written == lit.text_ && string != lit.json_;
        any = any || body || (cond.status_ ? in_range : equal);
      }
      if (!any) {
        return false;
      }
    }
    return true;
  }

  /** Whether a field is of a kind: `text` (a non-empty JSON string), `absent`, `object`, `natural`, `uuid` or `null`. */
  static bool kind_holds(const std::string& kind, const json::value* root, const std::string& path) {
    const json::value* value = nullptr;
    const auto found = find(root, path, value);
    const bool string = found == Found::VALUE && value->is_string() && !fraction(*value);
    return (kind == "absent" && found == Found::ABSENT) ||
      (found == Found::VALUE &&
        ((kind == "object" && value->is_object()) || (kind == "text" && string && !value->as_string().empty()) ||
          (kind == "natural" && value->is_int64() && value->as_int64() >= 0) ||
          (kind == "uuid" && string && uuid(value->as_string())) || (kind == "null" && value->is_null())));
  }

  /** The reply's code, cut from its field by `code_pattern_`, or else from the next of `codes_` that has one. */
  std::optional<std::string> code_of(const Reply& reply, bool* string = nullptr) const {
    auto code = code_in(reply, spec_->code_, spec_->code_pattern_, string);
    for (const auto& [path, pattern] : spec_->codes_) {
      if (!code || code->empty()) {
        code = code_in(reply, path, pattern, string);
      }
    }
    return code;
  }

  /** A code cut from its field is text; a whole field keeps its JSON kind in `string`. */
  static std::optional<std::string> code_in(
    const Reply& reply, const std::string& path, const std::string& cut, bool* string = nullptr
  ) {
    auto written = reply.text(path);
    const auto brace = cut.find("{}");
    if (string != nullptr) {
      *string = brace != std::string::npos || reply.string(path);
    }
    if (!written || brace == std::string::npos) {
      return written;
    }
    // `before{}after*tail`: the text starts with `before`, and with a star ends with `tail` after some text.
    const std::string_view pattern(cut);
    const auto before = pattern.substr(0, brace);
    auto after = pattern.substr(brace + 2);
    const auto star = after.find('*');
    const auto tail = star == std::string_view::npos ? std::string_view() : after.substr(star + 1);
    after = after.substr(0, star);
    const std::string_view text(*written);
    const auto to = text.find(after, before.size());
    if (text.substr(0, before.size()) != before || to == std::string_view::npos || to == before.size()) {
      return std::nullopt;
    }
    const auto rest = text.substr(to + after.size());
    if (
      star != std::string_view::npos && (rest.size() <= tail.size() || rest.substr(rest.size() - tail.size()) != tail)
    ) {
      return std::nullopt;
    }
    return std::string(text.substr(before.size(), to - before.size()));
  }

  bool success(const Call& call, const Reply& reply) const {
    return !unreadable(reply) && reply.status() >= 200 && reply.status() <= 299 &&
      holds(call.ok_ ? *call.ok_ : spec_->ok_, reply);
  }

  /** Whether `object = true` and the reply is not a JSON object. */
  bool unreadable(const Reply& reply) const {
    return spec_->object_ && (reply.root() == nullptr || !reply.root()->is_object());
  }

  bool matches_any(const std::vector<Pred>& preds, const Reply& reply) const {
    return std::any_of(preds.begin(), preds.end(), [&](const Pred& pred) {
      return holds(pred, reply);
    });
  }

  /** The error of a reply that is not a success; on a read only, it may be a refused login or a wait. */
  atl::BrokerError failed(const Call& call, const Reply& reply, bool order) {
    // An error a readable 2xx reply states carries no HTTP status, as the built-ins report it.
    const bool stated = reply.status() >= 200 && reply.status() <= 299 && reply.root() != nullptr;
    atl::BrokerError error =
      unknown(call.name_ + " answered " + std::to_string(reply.status()), stated ? 0 : reply.status());
    if (!spec_->code_.empty()) {
      error.broker_code_ = code_of(reply).value_or("");
    }
    if (!spec_->message_.empty()) {
      if (auto said = reply.text(spec_->message_)) {
        error.message_ += ": " + *said;
      }
    }
    const bool unauthorized = matches_any(spec_->unauthorized_, reply);
    if (unauthorized) {
      token_.reset();
    }
    if (unreadable(reply)) {
      error.message_ += order ? ", not a JSON object; the outcome is unknown" : ", not a JSON object";
      if (order) {
        error.retry_after_ = hold(call, reply);
      }
      return error;
    }
    if (order) {
      error.message_ += "; the outcome is unknown";
      error.retry_after_ = hold(call, reply);
      return error;
    }
    if (matches_any(spec_->rate_limited_, reply)) {
      error.category_ = atl::ErrorCategory::RATE_LIMIT;
      error.retry_after_ = wait(reply);
    } else if (unauthorized) {
      error.category_ = atl::ErrorCategory::AUTHENTICATION;
    } else if (reply.status() < 200 || reply.status() > 299) {
      error.category_ = atl::ErrorCategory::HTTP;
    }
    return error;
  }

  /** The wait a throttled reply states in its header, or the one its `rate_limited` reply has. */
  std::optional<std::chrono::seconds> wait(const Reply& reply) const {
    // A header's wait is a whole number, not below zero, or it is none.
    std::optional<long long> header;
    const auto written = spec_->retry_.empty() ? std::nullopt : reply.text(spec_->retry_, true);
    long long seconds = -1;
    if (written) {
      const auto parsed = std::from_chars(written->data(), written->data() + written->size(), seconds);
      seconds = parsed.ec == std::errc{} && parsed.ptr == written->data() + written->size() ? seconds : -1;
    }
    if (seconds >= 0) {
      if (spec_->retry_at_) {
        const auto now = std::chrono::duration_cast<std::chrono::seconds>(now_().time_since_epoch()).count();
        seconds = std::max<long long>(1, seconds - now);
      }
      if (!spec_->retry_unless_zero_) {
        header = seconds;
      } else if (seconds > 0) {
        header = std::min(seconds, day_seconds);
      }
    }
    for (std::size_t index = 0; index < spec_->rate_limited_.size(); ++index) {
      if (!holds(spec_->rate_limited_[index], reply)) {
        continue;
      }
      const auto message = spec_->stated_[index] ? stated_wait(said(reply)) : 0;
      if (header || message > 0) {
        return std::chrono::seconds(std::max(header.value_or(0), message));
      }
      if (spec_->waits_[index] > 0) {
        return std::chrono::seconds(spec_->waits_[index]);
      }
    }
    return header ? std::optional<std::chrono::seconds>(*header) : std::nullopt;
  }

  /** The reply's message, or its whole body where the message's object is not in it. */
  std::string said(const Reply& reply) const {
    const auto dot = spec_->message_.rfind('.');
    const json::value* object = reply.root();
    if (dot != std::string::npos) {
      find(reply.root(), std::string_view(spec_->message_).substr(0, dot), object);
    }
    if (object == nullptr || !object->is_object()) {
      return std::string(reply.http_.body());
    }
    return reply.text(spec_->message_).value_or("");
  }

  /** The wait of a rate-limited reply the spec paces, held on the call's host's budget where it has one. */
  std::optional<std::chrono::seconds> hold(const Call& call, const Reply& reply) {
    for (std::size_t index = 0; index < spec_->rate_limited_.size(); ++index) {
      if (spec_->paces_[index] && holds(spec_->rate_limited_[index], reply)) {
        const auto seconds = wait(reply);
        const auto pacer = pacers_.find(call.host_);
        if (seconds && pacer != pacers_.end()) {
          pacer->second->hold(*seconds);
        }
        return seconds;
      }
    }
    return std::nullopt;
  }

  /** Waits until the call's host, where it has a budget, admits a request of the class. */
  void pace(const Call& call, atl::network::RateLimitGroup group) {
    for (const auto& host : spec_->hosts_) {
      if (host.name_ != call.host_ || !host.budget_) {
        continue;
      }
      auto& pacer = pacers_[host.name_];
      if (!pacer) {
        pacer = std::make_unique<atl::network::RateLimitController>(*host.budget_);
      }
      while (!pacer->acquire(group)) {
        std::this_thread::sleep_for(std::max(pacer->delay_until(group), decltype(pacer->delay_until(group))(1)));
      }
    }
  }

  atl::network::HttpResponse dispatch(const Request& request, bool order) {
    try {
      return transport_(request);
    } catch (const std::exception& lost) {
      atl::BrokerError error;
      error.category_ = atl::ErrorCategory::TRANSPORT;
      error.reached_broker_ = true;
      error.message_ = std::string("no reply") + (order ? ", the outcome is unknown: " : ": ") + lost.what();
      throw Failure{std::move(error)};
    }
  }

  /** Gets a token where the spec has one; any failure is before the call, so nothing of it was sent. */
  void ensure_token() {
    if (!spec_->token_ || (token_ && (!expires_ || now_() + std::chrono::minutes(5) < *expires_))) {
      return;
    }
    const auto& call = chosen(*spec_->token_, {});
    const auto failed_token = [](std::string why) {
      atl::BrokerError error;
      error.category_ = atl::ErrorCategory::AUTHENTICATION;
      error.reached_broker_ = false;
      error.message_ = "not sent: the token request failed: " + std::move(why);
      return Failure{std::move(error)};
    };
    try {
      const auto request = build(call, {}, {});
      pace(call, atl::network::RateLimitGroup::AUTH);
      const auto http = transport_(request);
      const Reply reply(http);
      const bool two = reply.status() >= 200 && reply.status() <= 299;
      if (!two || (call.ok_ && !holds(*call.ok_, reply))) {
        auto failure = failed_token("it answered " + std::to_string(reply.status()));
        failure.error_.http_status_ = two && reply.root() != nullptr ? 0 : reply.status();
        failure.error_.broker_code_ = code_of(reply).value_or("");
        throw failure;
      }
      auto got = text(call, reply.root(), "token");
      if (!got || got->empty()) {
        throw failed_token("its reply has no token");
      }
      // An absolute expiry, where the reply has one, is read before a duration.
      std::optional<std::chrono::system_clock::time_point> expires;
      const auto* at_word = find_word(call, "expires_at");
      const auto at = at_word == nullptr ? std::nullopt : text(call, reply.root(), "expires_at");
      if (at) {
        expires = moment(parse_time(*at, at_word->format_, at_word->pattern_), false);
      } else if (const auto in = number(call, reply.root(), "expires_in")) {
        auto seconds = in->coefficient();
        for (auto scale = in->scale(); scale > 0; --scale) {
          seconds /= 10;
        }
        expires = now_() + std::chrono::seconds(seconds);
      }
      for (const char* word : {"expires_at", "expires_in"}) {
        const auto* one = find_word(call, word);
        if (!expires && one != nullptr && one->required_) {
          throw failed_token("its reply has no expiry");
        }
      }
      token_ = std::move(got);
      expires_ = expires;
    } catch (const Failure& failure) {
      token_.reset();
      expires_.reset();
      if (!failure.error_.reached_broker_) {
        throw;
      }
      throw failed_token(failure.error_.message_);
    } catch (const std::exception& raised) {
      token_.reset();
      expires_.reset();
      throw failed_token(raised.what());
    }
  }

  /** Sends a read and returns its successful reply. */
  atl::network::HttpResponse read(
    const Call& call, const Values& values, const std::vector<std::pair<std::string, std::string>>& extra
  ) {
    if (!call.incomplete_.empty()) {
      throw Failure{atl::adapter::incomplete_listing(call.name_ + " is incomplete: " + call.incomplete_)};
    }
    build(call, values, extra, true);
    ensure_token();
    current_ = values;
    const auto request = build(call, values, extra);
    pace(call, atl::network::RateLimitGroup::REFERENCE);
    auto http = dispatch(request, false);
    const Reply reply(http);
    if (!success(call, reply)) {
      throw Failure{failed(call, reply, false)};
    }
    return http;
  }

  /** Sends an order call: a success, a refusal the spec lists, or an unknown outcome. */
  atl::network::HttpResponse write(const Call& call, const Values& values) {
    build(call, values, {}, true);
    ensure_token();
    current_ = values;
    const auto request = build(call, values, {});
    pace(call, atl::network::RateLimitGroup::TRADING);
    auto http = dispatch(request, true);
    const Reply reply(http);
    if (unreadable(reply)) {
      throw Failure{failed(call, reply, true)};
    }
    // A success with a body condition needs no JSON reply.
    const bool body = call.ok_ && std::any_of(call.ok_->begin(), call.ok_->end(), [](const Cond& cond) {
      return !cond.status_ && cond.path_.empty();
    });
    if (success(call, reply) && (reply.root() != nullptr || body)) {
      return http;
    }
    if (matches_any(call.unknown_, reply)) {
      throw Failure{failed(call, reply, true)};
    }
    std::vector<Ack> acknowledgements;
    for (const auto& refusal : call.refused_) {
      acknowledgements.insert(acknowledgements.end(), refusal.acknowledgement_.begin(), refusal.acknowledgement_.end());
    }
    for (const auto& refusal : call.refused_) {
      const bool status_only = std::all_of(refusal.pred_.begin(), refusal.pred_.end(), [](const Cond& cond) {
        return cond.status_;
      });
      if (!holds(refusal.pred_, reply)) {
        continue;
      }
      if ((status_only && reply.root() == nullptr) || unacknowledged(acknowledgements, reply)) {
        atl::BrokerError error = failed(call, reply, true);
        // A reply that cannot be read refuses by its status alone, as `HTTP` unless `as` says otherwise.
        error.category_ = reply.root() == nullptr && !refusal.stated_ ? atl::ErrorCategory::HTTP : refusal.category_;
        error.opposing_order_pending_ = refusal.opposing_;
        if (error.category_ == atl::ErrorCategory::RATE_LIMIT) {
          error.retry_after_ = wait(reply);
        }
        error.message_ = call.name_ + " refused (" + refusal.name_ + ")";
        if (!spec_->message_.empty()) {
          if (auto said = reply.text(spec_->message_)) {
            error.message_ += ": " + *said;
          }
        }
        throw Failure{std::move(error)};
      }
    }
    throw Failure{failed(call, reply, true)};
  }

  /** Whether every acknowledgement field of the call is absent or in an empty form; an unreadable path blocks it. */
  static bool unacknowledged(const std::vector<Ack>& acknowledgements, const Reply& reply) {
    for (const auto& ack : acknowledgements) {
      const json::value* value = nullptr;
      const auto found = find(reply.root(), ack.path_, value);
      if (found == Found::ABSENT) {
        continue;
      }
      if (found != Found::VALUE) {
        return false;
      }
      if (value->is_string() && !fraction(*value)) {
        const std::string_view written(value->as_string());
        const bool zeros = !written.empty() && written.find_first_not_of('0') == std::string_view::npos;
        if (written.empty() || (ack.zero_ && zeros)) {
          continue;
        }
        return false;
      }
      const bool zero = (value->is_int64() && value->as_int64() == 0) ||
        (value->is_uint64() && value->as_uint64() == 0) || (fraction(*value) && number_of(*value)->coefficient() == 0);
      if (!(ack.number_zero_ && zero)) {
        return false;
      }
    }
    return true;
  }

  void same_symbol(const Call& call, const json::value* root, const std::string& symbol) const {
    const auto* word = find_word(call, "symbol");
    const auto* value = word == nullptr ? nullptr : field(call, root, *word);
    if (value == nullptr || !value->is_string()) {
      if (word != nullptr && word->required_) {
        throw std::runtime_error("a row has no symbol");
      }
      return;
    }
    if (const auto said = text(call, root, "symbol"); said && *said != symbol) {
      throw std::runtime_error("the reply is for `" + *said + "`, not `" + symbol + "`");
    }
  }

  static const Word* find_word(const Call& call, std::string_view word) {
    for (const auto& one : call.response_) {
      if (one.word_ == word) {
        return &one;
      }
    }
    return nullptr;
  }

  /** A word's field, or null where the reply lacks it. @throws std::runtime_error when its path leaves the reply. */
  const json::value* field(const Call& call, const json::value* root, const Word& word) const {
    const json::value* value = nullptr;
    bool past = false;
    const auto lookup = [this](std::string_view name) -> std::optional<std::string> {
      const auto known = current_.text_.find(name == "symbol" ? Name::SYMBOL : Name::CURRENCY);
      return known == current_.text_.end() ? std::nullopt : std::optional<std::string>(known->second);
    };
    const auto found = find(root, word.path_, value, lookup, &past);
    if (found == Found::LEFT || past) {
      throw std::runtime_error(word.word_ + ": the reply is not what the spec reads");
    }
    if (found == Found::UNMATCHED && call.no_match_ == NoMatch::NOT_LISTED) {
      auto error = atl::adapter::local_refusal("instrument_not_listed", spec_->name_ + " does not list it");
      error.reached_broker_ = true;
      throw Failure{std::move(error)};
    }
    if (found == Found::UNMATCHED) {
      throw Unmatched(word.word_ + ": no row matches");
    }
    if (word.format_ == Format::UNLESS_FIELD || word.format_ == Format::WHEN_FIELD) {
      const auto equals = word.pattern_.find('=');
      const json::value* other = nullptr;
      const bool same = find(root, word.pattern_.substr(0, equals), other) == Found::VALUE &&
        text_of(*other) == word.pattern_.substr(equals + 1);
      if (same == (word.format_ == Format::UNLESS_FIELD)) {
        return nullptr;
      }
    }
    return value;
  }

  std::optional<std::string> text(const Call& call, const json::value* root, std::string_view word) const {
    const auto* one = find_word(call, word);
    const auto* value = one == nullptr ? nullptr : field(call, root, *one);
    if (value == nullptr || value->is_null()) {
      return std::nullopt;
    }
    auto written = text_of(*value);
    if (!written) {
      throw std::runtime_error(std::string(word) + " is not a text");
    }
    const auto& pattern = one->pattern_;
    const auto brace = pattern.find("{}");
    if (one->format_ == Format::ADD) {
      return pattern.substr(0, brace) + *written + pattern.substr(brace + 2);
    }
    if (one->format_ == Format::STRIP) {
      const auto before = pattern.substr(0, brace);
      const auto after = pattern.substr(brace + 2);
      if (written->rfind(before, 0) == 0) {
        written->erase(0, before.size());
      }
      if (
        written->size() >= after.size() && written->compare(written->size() - after.size(), after.size(), after) == 0
      ) {
        written->erase(written->size() - after.size());
      }
      written->erase(std::min(written->find('_'), written->size()));
    }
    return written;
  }

  std::string required_text(const Call& call, const json::value* root, std::string_view word) const {
    auto written = text(call, root, word);
    if (!written || written->empty()) {
      throw std::runtime_error(std::string(word) + " is missing");
    }
    return std::move(*written);
  }

  /** A number word, the sum of its fields where several are read as it. */
  std::optional<atl::Decimal64> number(const Call& call, const json::value* root, std::string_view word) const {
    std::optional<atl::Decimal64> sum;
    for (const auto& one : call.response_) {
      const auto* value = one.word_ == word ? field(call, root, one) : nullptr;
      if (one.word_ == word && one.required_ && (value == nullptr || value->is_null())) {
        throw std::runtime_error(std::string(word) + " is missing");
      }
      auto got = value == nullptr ? std::nullopt : number_of(*value, one.unsigned_);
      if (got && one.format_ == Format::UNLESS_ZERO && got->coefficient() == 0) {
        got.reset();
      }
      if (got && one.format_ == Format::PERCENT) {
        if (got->scale() > 253) {
          throw std::runtime_error(std::string(word) + " is out of range");
        }
        got = atl::Decimal64(got->coefficient(), static_cast<std::uint8_t>(got->scale() + 2));
      }
      if (got && sum && !(sum = atl::decimal_add(*sum, *got))) {
        throw std::runtime_error(std::string(word) + " is out of range");
      }
      sum = sum ? sum : got;
    }
    return sum;
  }

  atl::Decimal64 required(const Call& call, const json::value* root, std::string_view word) const {
    const auto got = number(call, root, word);
    if (!got) {
      throw std::runtime_error(std::string(word) + " is missing");
    }
    return *got;
  }

  /** A session's bounds from two words, a time alone on the row's date; none unless both read and are in order. */
  std::optional<atl::SessionHours> hours(
    const Call& call, const json::value& row, const atl::Date& date, std::string_view opens, std::string_view closes
  ) const {
    const auto at = [&](std::string_view name) -> std::optional<std::chrono::system_clock::time_point> {
      const auto* word = find_word(call, name);
      const json::value* value = nullptr;
      if (word == nullptr || find(&row, word->path_, value) != Found::VALUE) {
        return std::nullopt;
      }
      try {
        auto stamp = parse_time(text_of(*value).value_or(""), word->format_, word->pattern_);
        stamp.date_ = stamp.date_ ? stamp.date_ : date;
        return moment(stamp, false);
      } catch (const std::exception&) {
        return std::nullopt;
      }
    };
    const auto start = at(opens);
    const auto end = at(closes);
    if (!start || !end || !(*start < *end)) {
      return std::nullopt;
    }
    return atl::SessionHours{*start, *end};
  }

  /** The case of a call these values and the environment choose, or the call. */
  const Call& chosen(const Call& call, const Values& values) const {
    const auto interval = values.text_.find(Name::INTERVAL);
    const auto day = [this](std::chrono::system_clock::time_point at) {
      return local_date(at, offset(at));
    };
    for (const auto& one : call.cases_) {
      if (
        (one.when_env_.empty() || one.when_env_ == env_) &&
        (one.when_interval_.empty() || (interval != values.text_.end() && interval->second == one.when_interval_)) &&
        (!one.when_today_ || !values.before_ || day(*values.before_) == day(now_()))
      ) {
        return one;
      }
    }
    return call;
  }

  /** Whether a row's fields hold a condition's texts; `is = "symbol"` where its symbol word has the market's shape. */
  bool row_holds(const Call& call, const Pred& pred, const json::value& row) const {
    for (const auto& cond : pred) {
      const json::value* value = nullptr;
      const auto written = find(&row, cond.path_, value) == Found::VALUE ? text_of(*value) : std::nullopt;
      const bool string = written && value->is_string();
      const bool any = std::any_of(cond.lits_.begin(), cond.lits_.end(), [&](const Lit& lit) {
        if (lit.is_ == "symbol") {
          const auto symbol = text(call, &row, "symbol");
          return symbol && well_formed(*symbol);
        }
        if (!lit.is_.empty()) {
          return kind_holds(lit.is_, &row, cond.path_);
        }
        return (lit.env_.empty() || lit.env_ == env_) && written && *written == lit.text_ && string != lit.json_;
      });
      if (!any) {
        return false;
      }
    }
    return true;
  }

  /** The market's offset from UTC at an instant. */
  std::chrono::minutes offset(std::chrono::system_clock::time_point at) const {
    if (spec_->time_zone_ != "America/New_York") {
      return spec_->utc_offset_;
    }
    // US daylight time: from the second Sunday of March to the first of November, at 02:00 local.
    const auto year = local_date(at, std::chrono::hours(-5)).year_;
    const auto sunday = [year](unsigned month, int nth) {
      const auto first = days_from_civil(year, month, 1);
      return first + (7 - ((first % 7) + 11) % 7) % 7 + 7 * (nth - 1);
    };
    const auto since = std::chrono::duration_cast<std::chrono::hours>(at.time_since_epoch()).count();
    const bool daylight = since >= sunday(3, 2) * 24 + 7 && since < sunday(11, 1) * 24 + 6;
    return std::chrono::hours(daylight ? -4 : -5);
  }

  /** The instant a market day begins. */
  std::chrono::system_clock::time_point midnight(const atl::Date& date) const {
    return instant(date, 0, offset(instant(date, 0, spec_->utc_offset_)));
  }

  /** A stamp's instant: a date alone is its local midnight where `dates` says so, a time alone today's. */
  std::optional<std::chrono::system_clock::time_point> moment(
    const Stamp& stamp, bool dates, std::optional<atl::Date> day = std::nullopt
  ) const {
    if (stamp.instant_) {
      return stamp.instant_;
    }
    if (stamp.date_ && (stamp.millis_ || dates)) {
      const auto standard = instant(*stamp.date_, stamp.millis_.value_or(0), spec_->utc_offset_);
      return instant(*stamp.date_, stamp.millis_.value_or(0), offset(standard));
    }
    if (stamp.millis_) {
      const auto today = day ? *day : local_date(now_(), offset(now_()));
      return instant(today, *stamp.millis_, offset(instant(today, *stamp.millis_, spec_->utc_offset_)));
    }
    return std::nullopt;
  }

  /** The time a reply states: `ordered_at`, or `date` and `time`, each in its format. */
  std::optional<std::chrono::system_clock::time_point> when(
    const Call& call, const json::value* root, bool* assumed = nullptr, std::optional<atl::Date> day = std::nullopt
  ) const {
    Stamp stamp;
    for (const char* word : {"ordered_at", "date", "time"}) {
      const auto* found = find_word(call, word);
      if (found == nullptr) {
        continue;
      }
      const auto written = text(call, root, word);
      if (!written || written->empty()) {
        continue;
      }
      const auto read = parse_time(*written, found->format_, found->pattern_);
      stamp.instant_ = stamp.instant_ ? stamp.instant_ : read.instant_;
      stamp.date_ = stamp.date_ ? stamp.date_ : read.date_;
      stamp.millis_ = stamp.millis_ ? stamp.millis_ : read.millis_;
    }
    if (assumed != nullptr) {
      *assumed = !stamp.instant_ && !stamp.date_ && stamp.millis_ && !day;
      if (!stamp.instant_ && stamp.date_ && !stamp.millis_) {
        return std::nullopt;
      }
    }
    return moment(stamp, true, day);
  }

  /** A reference from its parts, or none when a part is empty or holds a separator. */
  std::optional<std::string> compose(const std::vector<std::string>& parts) const {
    std::string out;
    for (std::size_t index = 0; index < parts.size(); ++index) {
      if (parts[index].empty()) {
        return std::nullopt;
      }
      for (const auto& separator : spec_->separators_) {
        if (parts[index].find(separator) != std::string::npos) {
          return std::nullopt;
        }
      }
      out += (index == 0 ? "" : spec_->separators_[index - 1]) + parts[index];
    }
    return out;
  }

  /** A reference's parts, or a refusal before sending. */
  std::vector<std::string> split(const std::string& reference) const {
    std::vector<std::string> parts;
    std::size_t from = 0;
    for (const auto& separator : spec_->separators_) {
      const auto at = reference.find(separator, from);
      if (at == std::string::npos) {
        refuse("invalid_reference", "`" + reference + "` is not a reference of " + spec_->name_);
      }
      parts.push_back(reference.substr(from, at - from));
      from = at + separator.size();
    }
    parts.push_back(reference.substr(from));
    if (!compose(parts) || *compose(parts) != reference) {
      refuse("invalid_reference", "`" + reference + "` is not a reference of " + spec_->name_);
    }
    return parts;
  }

  /** A code's word through a field's table; the code itself where the field has none. */
  std::optional<std::string> word(const Call& call, const json::value& row, std::string_view kind) const {
    const auto* found = find_word(call, kind);
    if (found == nullptr) {
      return std::nullopt;
    }
    const auto written = text(call, &row, kind);
    if (!written) {
      return std::nullopt;
    }
    if (const auto* codes = table(found->table_)) {
      std::optional<std::string> named;
      for (const auto* list : {&codes->codes_, &codes->read_}) {
        for (const auto& [code, one] : *list) {
          const bool holds = codes->contains_ ? written->find(code) != std::string::npos : code == *written;
          if (holds) {
            named = !named || *named == one ? one : std::string();
          }
        }
      }
      return named.value_or("");
    }
    return written;
  }

  /** Whether a row's number words compare as stated; a word absent compares false. */
  bool compared(const Call& call, const std::vector<Call::StatusRule::Compare>& compare, const json::value& row) const {
    const auto amount = [&](const std::string& word) {
      return word == "0" ? std::optional<atl::Decimal64>(atl::Decimal64()) : number(call, &row, word);
    };
    return std::all_of(compare.begin(), compare.end(), [&](const auto& one) {
      const auto left = amount(one.left_);
      const auto right = amount(one.right_);
      if (!left || !right) {
        return false;
      }
      const auto difference = atl::decimal_subtract(*left, *right);
      const auto sign = difference ? difference->coefficient() : 0;
      return difference && (one.op_ == '=' ? sign == 0 : one.op_ == '<' ? sign < 0 : sign > 0);
    });
  }

  /** A listed order's status from the first of its call's rules that holds; unknown when none does. */
  atl::OrderStatus ruled(const Call& call, const json::value& row) const {
    for (const auto& rule : call.status_) {
      if (!compared(call, rule.compare_, row) || !row_holds(call, rule.when_, row)) {
        continue;
      }
      if (rule.read_.empty()) {
        return status_of(rule.is_);
      }
      for (const auto& one : call.response_) {
        const auto* value = one.word_ == "status" && one.table_ == rule.read_ ? field(call, &row, one) : nullptr;
        const auto written = value == nullptr ? std::nullopt : text_of(*value);
        const auto* codes = table(one.table_);
        if (!written || codes == nullptr) {
          continue;
        }
        for (const auto* list : {&codes->codes_, &codes->read_}) {
          for (const auto& [code, said] : *list) {
            if (codes->contains_ ? written->find(code) != std::string::npos : code == *written) {
              return status_of(said);
            }
          }
        }
      }
    }
    return atl::OrderStatus::UNKNOWN;
  }

  atl::Result<std::vector<atl::OrderSnapshot>> orders(const Call& given, const Values& values) {
    const auto& call = chosen(given, values);
    return attempt<std::vector<atl::OrderSnapshot>>([&] {
      std::vector<atl::OrderSnapshot> out;
      listing(call, values, [&](const json::value& row) {
        atl::OrderSnapshot order;
        std::vector<std::string> parts;
        for (const auto& part : spec_->parts_) {
          parts.push_back(text(call, &row, part).value_or(""));
        }
        const auto reference = compose(parts);
        if (!reference) {
          throw Failure{atl::adapter::incomplete_listing(call.name_ + " listed an order its reference cannot name")};
        }
        order.order_id_ = *reference;
        order.instrument_ = row_instrument(call, row);
        order.name_ = text(call, &row, "name").value_or("");
        const auto side = word(call, row, "side");
        if (side != std::optional<std::string>("buy") && side != std::optional<std::string>("sell")) {
          throw Failure{atl::adapter::incomplete_listing(call.name_ + " listed an order of an unknown side")};
        }
        order.side_ = *side == "buy" ? atl::OrderSide::BUY : atl::OrderSide::SELL;
        order.type_ = type_of(word(call, row, "order_type").value_or(""));
        order.time_in_force_ = lasting_of(word(call, row, "time_in_force").value_or(""));
        order.session_ = session_of(stated(call, &row, "session").value_or(""));
        order.venue_ = venue_of(stated(call, &row, "venue").value_or(""));
        order.status_ = call.status_.empty() ? status_of(word(call, row, "status").value_or("")) : ruled(call, row);
        const auto* quantity = find_word(call, "quantity");
        const auto stated = number(call, &row, "quantity");
        order.quantity_ = stated || quantity == nullptr || quantity->format_ != Format::OR_FILLED ?
          required(call, &row, "quantity") :
          required(call, &row, "filled");
        order.price_ = number(call, &row, "price");
        order.order_amount_ = number(call, &row, "amount");
        order.trigger_price_ = number(call, &row, "trigger_price");
        order.currency_ = row_currency(call, row);
        order.canceled_at_ = at(call, &row, "canceled_at");
        order.execution_.filled_at_ = at(call, &row, "filled_at");
        for (
          const auto& [word, money] :
          {std::pair{"commission", &order.execution_.commission_}, std::pair{"tax", &order.execution_.tax_}}
        ) {
          if (const auto amount = number(call, &row, word)) {
            *money = atl::Money{*amount, order.currency_};
          }
        }
        if (const auto filled = number(call, &row, "filled")) {
          order.execution_.filled_quantity_ = *filled;
        } else if (const auto remaining = number(call, &row, "remaining")) {
          order.execution_.filled_quantity_ =
            atl::decimal_subtract(order.quantity_, *remaining).value_or(atl::Decimal64());
        }
        order.execution_.average_filled_price_ = number(call, &row, "average_price");
        const auto amount = number(call, &row, "filled_amount");
        const auto& filled = order.execution_.filled_quantity_;
        // With `average`, an amount counts only for a fill, and a negative one is none.
        if (amount && (call.average_ < 0 || (filled.coefficient() > 0 && amount->coefficient() >= 0))) {
          order.execution_.filled_amount_ = atl::Money{*amount, order.currency_};
          if (!order.execution_.average_filled_price_ && call.average_ >= 0) {
            order.execution_.average_filled_price_ =
              atl::decimal_divide(*amount, filled, static_cast<std::uint8_t>(call.average_));
          }
        }
        bool assumed = false;
        // A history of one day dates a time alone by that day.
        const auto day = values.from_ && values.from_ == values.to_ ? values.from_ : std::nullopt;
        order.ordered_at_ = when(call, &row, &assumed, day);
        order.ordered_date_assumed_ = assumed;
        out.push_back(std::move(order));
        return false;
      });
      return out;
    });
  }

  /**
   * Reads every page of a listing, each row to `take`, until it ends or `take` says it has enough.
   * @return The last cursor carried, where a partial listing stopped short.
   */
  template <class Take>
  std::optional<std::string> listing(
    const Call& call, const Values& values, Take take, const std::function<void(const json::value*)>& each = nullptr
  ) {
    std::optional<std::chrono::system_clock::time_point> back = values.before_;
    const auto incomplete = [&](const std::string& why) {
      return Failure{atl::adapter::incomplete_listing(call.name_ + " is incomplete: " + why)};
    };
    std::vector<std::pair<std::string, std::string>> carried;
    std::vector<std::vector<std::pair<std::string, std::string>>> sent;
    std::vector<std::string> seen;
    std::optional<std::string> cursor;
    const auto* paging = call.paging_ ? &*call.paging_ : nullptr;
    offered_ = false;
    for (int page = 0;; ++page) {
      std::vector<std::pair<std::string, std::string>> extra;
      if (paging != nullptr) {
        for (const auto& field : paging->request_) {
          if (page > 0 && field.next_ == "+1") {
            extra.emplace_back(field.field_, std::to_string(std::stoll(field.first_.value_or("0")) + page));
          } else if (page > 0) {
            extra.emplace_back(field.field_, field.next_);
          } else if (field.first_) {
            extra.emplace_back(field.field_, *field.first_);
          }
        }
      }
      extra.insert(extra.end(), carried.begin(), carried.end());
      Values sending = values;
      sending.before_ = back;
      const auto http = read(call, sending, extra);
      const Reply reply(http);
      if (each) {
        each(reply.root());
      }
      const json::value* rows = nullptr;
      const auto found = find(reply.root(), call.rows_, rows);
      const json::array none;
      const bool empty = call.rows_optional_ &&
        (found == Found::ABSENT || (call.rows_null_ && found == Found::VALUE && rows->is_null()));
      if (!empty && (found != Found::VALUE || !rows->is_array())) {
        throw incomplete("the reply has no rows");
      }
      const auto& items = empty ? none : rows->as_array();
      // Skipped rows count toward a full page.
      if (paging != nullptr && paging->full_page_ > 0 && items.size() >= paging->full_page_) {
        throw incomplete("a full page may have left rows out");
      }
      bool enough = false;
      std::size_t taken = 0;
      std::optional<std::chrono::system_clock::time_point> oldest;
      for (const auto& row : items) {
        if (paging != nullptr && paging->back_) {
          const auto at = when(call, &row);
          oldest = at && (!oldest || *at < *oldest) ? at : oldest;
        }
        if (!call.unique_.empty()) {
          std::string key;
          if (call.unique_ == "reference") {
            std::vector<std::string> parts;
            for (const auto& part : spec_->parts_) {
              parts.push_back(text(call, &row, part).value_or(""));
            }
            key = compose(parts).value_or("");
          } else {
            key = text(call, &row, call.unique_).value_or("");
          }
          if (std::find(seen.begin(), seen.end(), key) != seen.end()) {
            throw incomplete("two rows share the " + call.unique_ + " " + key);
          }
          seen.push_back(key);
        }
        const auto any = [&](const std::vector<Pred>& preds) {
          return std::any_of(preds.begin(), preds.end(), [&](const Pred& pred) {
            return row_holds(call, pred, row);
          });
        };
        if (!call.require_.empty() && !any(call.require_)) {
          throw std::runtime_error("a row holds none of the fields " + call.name_ + " requires");
        }
        const bool skipped = call.skip_ && row_holds(call, *call.skip_, row) && compared(call, call.skip_compare_, row);
        if (
          skipped || (call.keep_ && !(row_holds(call, *call.keep_, row) && compared(call, call.keep_compare_, row)))
        ) {
          continue;
        }
        if (any(call.fail_)) {
          throw std::runtime_error("a row of " + call.name_ + " is one it cannot read");
        }
        // A row the caller leaves out does not count.
        const std::optional<bool> took = take(row);
        if (!took) {
          continue;
        }
        ++taken;
        enough = *took || enough;
      }
      std::vector<std::pair<std::string, std::string>> next;
      bool complete = paging != nullptr && !paging->carry_.empty();
      bool malformed = false;
      // A numbered page with no carry is followed by the next number.
      const bool numbered = paging != nullptr && paging->carry_.empty() &&
        std::any_of(paging->request_.begin(), paging->request_.end(), [](const PageField& field) {
          return field.next_ == "+1";
        });
      for (const auto& carry : paging != nullptr ? paging->carry_ : std::vector<Carry>{}) {
        const json::value* last = nullptr;
        const bool row = carry.from_.rfind("last.", 0) == 0;
        if (row && !items.empty()) {
          find(&items.back(), std::string_view(carry.from_).substr(5), last);
        }
        auto got = row ? (last == nullptr ? std::nullopt : text_of(*last)) : reply.text(carry.from_, true);
        const json::value* field = nullptr;
        malformed = malformed ||
          (paging->text_cursor_ && !row && find(reply.root(), carry.from_, field) == Found::VALUE &&
            !field->is_null() && (!field->is_string() || fraction(*field)));
        if (got && !got->empty()) {
          next.emplace_back(carry.field_, std::move(*got));
        } else {
          complete = false;
        }
      }
      if (paging != nullptr && paging->more_) {
        const auto flag = reply.text(paging->more_->path_, true);
        const auto& more = paging->more_->values_;
        offered_ = flag && std::find(more.begin(), more.end(), *flag) != more.end();
      }
      // A partial series carries this page's cursor, none where it has none or adds no row.
      cursor = complete && taken > 0 ? std::optional<std::string>(next.front().second) : std::nullopt;
      const bool asked = !values.through_ || *values.through_ || paging == nullptr || paging->always_;
      if (
        enough || paging == nullptr || !asked || (paging->page_size_ > 0 && items.size() < paging->page_size_) ||
        (paging->partial_ && taken == 0)
      ) {
        return cursor;
      }
      // A page that ends the listing is not failed by its cursor.
      const auto unreadable = [&] {
        if (malformed) {
          throw std::runtime_error("the reply's cursor is not a text");
        }
      };
      if (!paging->more_) {
        unreadable();
      }
      if (paging->more_) {
        if (reply.absent(paging->more_->path_)) {
          if (paging->absent_last_ || paging->last_other_) {
            return cursor;
          }
          throw incomplete("the page flag is missing");
        }
        const auto flag = reply.text(paging->more_->path_, true);
        if (!flag) {
          throw incomplete("the page flag is not a text");
        }
        const auto in = [&](const std::optional<Flag>& listed) {
          return listed && std::find(listed->values_.begin(), listed->values_.end(), *flag) != listed->values_.end();
        };
        if (in(paging->last_) || (paging->last_other_ && !in(paging->more_))) {
          return cursor;
        }
        unreadable();
        if (!in(paging->more_)) {
          throw incomplete("the page flag says `" + *flag + "`");
        }
        if (!complete && !numbered) {
          throw incomplete("another page follows, but the reply gives no cursor for it");
        }
        if (items.empty()) {
          throw incomplete("a page offered another but held no row");
        }
      } else if (
        next.empty() && !paging->back_ &&
        std::none_of(paging->request_.begin(), paging->request_.end(), [](const PageField& field) {
          return field.next_ == "+1";
        })
      ) {
        return cursor;
      }
      if (paging->partial_ && !complete && !numbered && !paging->back_) {
        return cursor;
      }
      if (paging->back_) {
        if (!oldest) {
          return cursor;
        }
        const auto before = *oldest + std::chrono::milliseconds(*paging->back_);
        const auto asked = values.before_.value_or(now_());
        if (paging->same_day_ && !(local_date(before, offset(before)) == local_date(asked, offset(asked)))) {
          return cursor;
        }
        if (back && before >= *back) {
          throw incomplete("the bars do not go back");
        }
        back = before;
      } else if (!next.empty() && (std::find(sent.begin(), sent.end(), next) != sent.end() || next == carried)) {
        if (paging->partial_) {
          return cursor;
        }
        throw incomplete("the cursor repeats");
      }
      if (page + 1 >= paging->max_pages_) {
        if (paging->partial_) {
          return cursor;
        }
        throw incomplete("it stopped at " + std::to_string(paging->max_pages_) + " pages with more offered");
      }
      sent.push_back(carried);
      carried = std::move(next);
    }
  }

  const Spec* spec_;
  Settings settings_;
  std::string env_;
  std::unique_ptr<Network> network_;
  Transport transport_;
  Clock now_;
  std::optional<std::string> token_;
  std::optional<std::chrono::system_clock::time_point> expires_;
  std::map<std::string, std::unique_ptr<atl::network::RateLimitController>> pacers_;
  /** @brief The values of the call last sent, which row picks read. */
  Values current_;
  /** @brief The instant the last request sent for `before`, as sent, its clock fallback included. */
  mutable std::optional<std::chrono::system_clock::time_point> sent_before_;
  /** @brief Whether the last page a listing read offered another, with what to ask for it. */
  bool offered_{false};
  /** @brief The last calendar read, where the spec reuses it. */
  std::optional<atl::TradingCalendar> kept_;
};

} // namespace engine
