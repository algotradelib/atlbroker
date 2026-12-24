// The forms of a spec, each shown on a generated client through the library's `BlockingSession` and a scripted
// transport that records every request; the specs are tests/specs/*.toml and the variants tests/cpp.rs makes.

#include <ahead.hpp>
#include <edsign.hpp>
#include <forms.hpp>
#include <jwt.hpp>
#include <sample.hpp>
#include <sideless.hpp>
#include <strict.hpp>
#include <variant.hpp>
#include <words.hpp>

#include <algotradelib/runner>

#include <catch2/catch_test_macros.hpp>

#include <deque>
#include <tuple>

namespace {

namespace atl = algotradelib;
namespace http = boost::beast::http;
using atl::runner::SendOutcome;

using Header = std::pair<std::string, std::string>;

atl::network::HttpResponse reply(int status, std::string body, std::vector<Header> headers = {}) {
  atl::network::HttpResponse out;
  out.result(static_cast<unsigned>(status));
  for (const auto& [name, value] : headers) {
    out.set(name, value);
  }
  out.body() = std::move(body);
  return out;
}

// 2026-03-02T16:00:00Z, 11:00 in New York.
std::chrono::system_clock::time_point noon() {
  return std::chrono::system_clock::time_point{} + std::chrono::seconds(1772467200);
}

std::int64_t epoch_ms(std::chrono::system_clock::time_point at) {
  return std::chrono::duration_cast<std::chrono::milliseconds>(at.time_since_epoch()).count();
}

struct Sent {
  std::string origin_;
  http::verb method_;
  std::string target_;
  std::string body_;
  std::vector<Header> headers_;
};

// Replies in order, a throw for an empty one; token requests get `token_` and are kept apart.
struct Script {
  std::deque<std::optional<atl::network::HttpResponse>> replies_;
  std::vector<Sent> sent_;
  std::vector<Sent> tokens_;
  std::chrono::system_clock::time_point now_ = noon();
  atl::network::HttpResponse token_ = reply(200, R"({"access_token":"T","expires_in":3600})");

  template <class Request>
  atl::network::HttpResponse answer(const Request& request) {
    Sent sent{request.origin_, request.method_, request.target_, request.body_, request.headers_};
    if (request.target_ == "/oauth/token") {
      tokens_.push_back(std::move(sent));
      return token_;
    }
    sent_.push_back(std::move(sent));
    REQUIRE(!replies_.empty());
    auto next = std::move(replies_.front());
    replies_.pop_front();
    if (!next) {
      throw std::runtime_error("connection reset");
    }
    return *next;
  }

  void add(int status, std::string body, std::vector<Header> headers = {}) {
    replies_.emplace_back(reply(status, std::move(body), std::move(headers)));
  }

  void lose() {
    replies_.emplace_back(std::nullopt);
  }
};

// A client through the library's `BlockingSession`, as a run calls it.
template <class Client>
struct Broker {
  atl::BlockingSession<Client> session_;

  auto place(const atl::OrderRequest& order) {
    return session_.place(order);
  }

  auto cancel(const std::string& reference) {
    atl::OrderRef<typename atl::BrokerTraits<Client>::BrokerTag> ref;
    ref.primary_ = reference;
    atl::AmendInstruction all;
    all.all_remaining_ = true;
    return session_.cancel(ref, all);
  }

  auto quote(const atl::InstrumentId& id) {
    return session_.quote(id);
  }

  auto holdings() {
    return session_.holdings();
  }

  auto instrument(const atl::InstrumentId& id) {
    return session_.instrument(id);
  }

  auto buying_power(const atl::Currency& currency) {
    return session_.buying_power(currency);
  }

  auto bars(const atl::BarQuery& query) {
    return session_.bars(query);
  }

  auto working_orders() {
    return session_.working_orders();
  }

  auto order_history(const atl::Date& from, const atl::Date& to) {
    atl::OrderHistoryQuery query;
    query.from_ = from;
    query.to_ = to;
    return session_.order_history(query);
  }

  auto calendar(std::optional<atl::Date> from = std::nullopt, atl::Country country = atl::Country::US) {
    return session_.calendar(country, from);
  }
};

template <class Operations, class Config>
auto connect(const std::shared_ptr<Script>& script, Config config) {
  using Client = atl::adapter::BasicBroker<Operations>;
  Operations operations(
    std::move(config),
    [script](const auto& request) {
      return script->answer(request);
    },
    [script] {
      return script->now_;
    }
  );
  return std::make_shared<Broker<Client>>(
    Broker<Client>{atl::BlockingSession<Client>(std::make_shared<Client>(std::move(operations), noon), {})}
  );
}

// The login and options of sample.toml and its variants.
template <class Config>
Config account(const char* env = "real") {
  Config out;
  out.env_ = env;
  out.login_.key_ = "K";
  out.login_.secret_ = "S";
  out.login_.account_number_ = "ACC";
  out.options_.account_ = "A1";
  return out;
}

template <class Config>
Config keyed(const char* env = "real") {
  Config out;
  out.env_ = env;
  out.login_.key_ = "K";
  return out;
}

auto sample_client(const std::shared_ptr<Script>& script) {
  return connect<sample::Operations>(script, account<sample::Config>());
}

auto variant_client(const std::shared_ptr<Script>& script) {
  return connect<variant::Operations>(script, account<variant::Config>());
}

auto forms_client(const std::shared_ptr<Script>& script, const char* env = "real") {
  return connect<forms::Operations>(script, keyed<forms::Config>(env));
}

auto strict_client(const std::shared_ptr<Script>& script) {
  return connect<strict::Operations>(script, keyed<strict::Config>());
}

template <class Operations, class Config>
auto signed_client(const std::shared_ptr<Script>& script, std::string secret) {
  auto config = keyed<Config>();
  config.login_.secret_ = std::move(secret);
  return connect<Operations>(script, std::move(config));
}

atl::InstrumentId us(std::string symbol) {
  return atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, std::move(symbol)};
}

atl::OrderRequest order(
  std::string symbol, atl::OrderSide side, atl::OrderType type, std::string quantity, std::optional<std::string> price,
  atl::TimeInForce lasts = atl::TimeInForce::DAY
) {
  atl::OrderRequest out;
  out.instrument_ = us(std::move(symbol));
  out.side_ = side;
  out.type_ = type;
  out.time_in_force_ = lasts;
  out.quantity_ = atl::Decimal64::parse(quantity);
  if (price) {
    out.price_ = atl::Decimal64::parse(*price);
  }
  return out;
}

atl::OrderRequest buy() {
  return order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, "10", "101.5");
}

atl::BarQuery bars_of(atl::BarInterval interval, int count) {
  atl::BarQuery query;
  query.instrument_ = us("AAPL");
  query.interval_ = interval;
  query.count_ = count;
  return query;
}

const atl::Date day{2026, 3, 2};
const std::string placed = R"({"result":"0","data":{"ord_no":"0001","org_no":"B1"}})";
const std::string sample_quote = R"({"result":"0","data":{"last":"1","at":"2026-03-02T15:00:00Z"}})";

// A sample listing row and page.
std::string row(std::string ord_no, std::string code, std::string filled = "0") {
  return R"({"ord_no":)" + ord_no + R"(,"org_no":"B1","code":")" + code +
    R"(","side":"BUY","ord_type":"LMT","state":"OPEN","qty":"10","price":"101.5","filled":")" + filled + R"("})";
}

std::string page(const std::vector<std::string>& rows, std::string extra = "") {
  std::string out = R"({"result":"0","data":{)" + extra + R"("rows":[)";
  for (std::size_t index = 0; index < rows.size(); ++index) {
    out += (index == 0 ? "" : ",") + rows[index];
  }
  return out + "]}}";
}

template <class Result>
SendOutcome outcome(const Result& result) {
  REQUIRE(!result);
  return atl::runner::outcome_of(result.error());
}

template <class Result>
bool incomplete(const Result& result) {
  return !result && result.error().broker_code_ == "incomplete_listing";
}

std::vector<Header> without_auth(std::vector<Header> headers) {
  headers.erase(headers.begin(), headers.begin() + 2);
  return headers;
}

std::string unbase64(std::string text, bool url = false) {
  if (url) {
    std::replace(text.begin(), text.end(), '-', '+');
    std::replace(text.begin(), text.end(), '_', '/');
    text.append((4 - text.size() % 4) % 4, '=');
  }
  std::string out(text.size(), '\0');
  const auto count = EVP_DecodeBlock(
    reinterpret_cast<unsigned char*>(out.data()), reinterpret_cast<const unsigned char*>(text.data()),
    static_cast<int>(text.size())
  );
  out.resize(static_cast<std::size_t>(count) - static_cast<std::size_t>(std::count(text.end() - 2, text.end(), '=')));
  return out;
}

std::string unpercent(const std::string& text) {
  std::string out;
  for (std::size_t at = 0; at < text.size(); ++at) {
    if (text[at] == '%') {
      out += static_cast<char>(std::stoi(text.substr(at + 1, 2), nullptr, 16));
      at += 2;
    } else {
      out += text[at];
    }
  }
  return out;
}

// 2026-03-02 and `day` days later, at a UTC hour.
std::chrono::system_clock::time_point utc(int day, int hour, int minute = 0) {
  return std::chrono::system_clock::time_point{} + std::chrono::hours(24 * (20514 + day) + hour) +
    std::chrono::minutes(minute);
}

template <class Operations>
using Caps = atl::BrokerCaps<atl::adapter::BasicBroker<Operations>>;

} // namespace

// The file: [market], [token], [signing] and [hosts].

TEST_CASE(
  "a call refuses an instrument of another country venue or symbol shape and has the market's grid", "[market]"
) {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  for (
    const auto& id :
    {atl::InstrumentId{atl::Country::KR, atl::Venue::UNSPECIFIED, "AAPL"},
      atl::InstrumentId{atl::Country::US, atl::Venue::KRX, "AAPL"}, us("BRK.B"), us("ABCDEFGHI")}
  ) {
    CHECK(outcome(client->quote(id)) == SendOutcome::REFUSED_LOCALLY);
  }
  auto sample = sample_client(script);
  auto routed = buy();
  routed.venue_ = atl::Venue::KRX;
  const auto result = sample->place(routed);
  REQUIRE(!result);
  CHECK(result.error().broker_code_ == "venue_unsupported");
  CHECK(script->sent_.empty());
  script->add(200, R"({"result":[{"ticker":"AAPL","name":"Apple"}]})");
  const auto listed = client->instrument(us("AAPL"));
  REQUIRE(listed);
  CHECK(listed.value().lot_size_ == atl::Decimal64::parse("1"));
  CHECK(listed.value().price_rule_.bands_.size() == 2);
}

TEST_CASE("a token is asked in its form body and again before it expires or after a refused read", "[token]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  for (const int after : {0, 3299, 3301}) {
    script->now_ = noon() + std::chrono::seconds(after);
    script->add(200, placed);
    REQUIRE(client->place(buy()));
  }
  REQUIRE(script->tokens_.size() == 2);
  CHECK(script->tokens_[0].body_ == "grant_type=client_credentials&appkey=K&appsecret=S");
  script->add(401, "{}");
  script->add(200, placed);
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  REQUIRE(client->place(buy()));
  CHECK(script->tokens_.size() == 3);
  script->add(401, R"({"result":"9"})");
  script->add(200, sample_quote);
  const auto refused = client->quote(us("AAPL"));
  REQUIRE(!refused);
  CHECK(refused.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  REQUIRE(client->quote(us("AAPL")));
  CHECK(script->tokens_.size() == 4);
}

TEST_CASE("a token that cannot be had sends nothing and keeps nothing", "[token]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->token_ = reply(500, "");
  const auto failed = client->place(buy());
  CHECK(outcome(failed) == SendOutcome::REFUSED_LOCALLY);
  CHECK(failed.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  script->token_ = reply(403, R"({"result":"9","error":{"code":"T1"}})");
  const auto refused = client->quote(us("AAPL"));
  REQUIRE(!refused);
  CHECK(!refused.error().reached_broker_);
  CHECK(refused.error().http_status_ == 403);
  CHECK(refused.error().broker_code_ == "T1");
  CHECK(script->sent_.empty());

  script->token_ = reply(200, R"({"access_token":"T1","expires_in":100})");
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  script->now_ += std::chrono::seconds(50);
  script->token_ = reply(200, R"({"access_token":"T2","expires_in":"soon"})");
  CHECK(outcome(client->place(buy())) == SendOutcome::REFUSED_LOCALLY);
  script->token_ = reply(200, R"({"access_token":"T3","expires_in":3600})");
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  CHECK(script->tokens_.size() == 5);
  REQUIRE(script->sent_.size() == 2);
  CHECK(script->sent_[1].headers_[0].second == "Bearer T3");

  auto other = std::make_shared<Script>();
  auto variant = variant_client(other);
  other->token_ = reply(200, R"({"error":"denied"})");
  const auto denied = variant->quote(us("AAPL"));
  REQUIRE(!denied);
  CHECK(denied.error().http_status_ == 0);
}

TEST_CASE("a token's expires_at is read before expires_in and a reply without either fails", "[token]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  const auto now = std::chrono::duration_cast<std::chrono::seconds>(script->now_.time_since_epoch()).count();
  script->token_ =
    reply(200, R"({"access_token":"T","expires_in":3600,"expires_at":)" + std::to_string(now + 120) + "}");
  script->add(200, placed);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  REQUIRE(client->place(buy()));
  CHECK(script->tokens_.size() == 2);
  script->token_ = reply(200, R"({"access_token":"T"})");
  CHECK(outcome(client->place(buy())) == SendOutcome::REFUSED_LOCALLY);
}

TEST_CASE("an ed25519 signature covers the query sent and a bad key sends nothing", "[signing]") {
  std::unique_ptr<EVP_PKEY, decltype(&EVP_PKEY_free)> key(
    EVP_PKEY_Q_keygen(nullptr, nullptr, "ED25519"), &EVP_PKEY_free
  );
  std::unique_ptr<BIO, decltype(&BIO_free)> bio(BIO_new(BIO_s_mem()), &BIO_free);
  REQUIRE(PEM_write_bio_PrivateKey(bio.get(), key.get(), nullptr, nullptr, 0, nullptr, nullptr) == 1);
  char* data = nullptr;
  const auto size = BIO_get_mem_data(bio.get(), &data);
  auto script = std::make_shared<Script>();
  auto client =
    signed_client<edsign::Operations, edsign::Config>(script, std::string(data, static_cast<std::size_t>(size)));
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1"}]})");
  REQUIRE(client->quote(us("AAPL")));
  const auto& target = script->sent_[0].target_;
  const auto at = target.find("&signature=");
  REQUIRE(at != std::string::npos);
  const auto payload = target.substr(target.find('?') + 1, at - target.find('?') - 1);
  CHECK(payload == "code=XAAPL&ts=1772467200000");
  const auto signature = unbase64(unpercent(target.substr(at + 11)));
  std::unique_ptr<EVP_MD_CTX, decltype(&EVP_MD_CTX_free)> context(EVP_MD_CTX_new(), &EVP_MD_CTX_free);
  REQUIRE(EVP_DigestVerifyInit(context.get(), nullptr, nullptr, nullptr, key.get()) == 1);
  CHECK(
    EVP_DigestVerify(
      context.get(), reinterpret_cast<const unsigned char*>(signature.data()), signature.size(),
      reinterpret_cast<const unsigned char*>(payload.data()), payload.size()
    ) == 1
  );

  auto refused = std::make_shared<Script>();
  auto bad = signed_client<edsign::Operations, edsign::Config>(refused, "not a key");
  const auto failed = bad->quote(us("AAPL"));
  CHECK(outcome(failed) == SendOutcome::REFUSED_LOCALLY);
  CHECK(failed.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  CHECK(failed.error().message_.find("not a key") == std::string::npos);
  CHECK(refused->sent_.empty());
}

TEST_CASE("a jwt claims the access key a fresh nonce and the fields hash and an unsigned call has none", "[signing]") {
  auto script = std::make_shared<Script>();
  auto client = signed_client<jwt::Operations, jwt::Config>(script, "S3CRET");
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1"}]})");
  script->add(200, R"({"rows":[]})");
  script->add(200, R"({"rows":[]})");
  REQUIRE(client->quote(us("AAPL")));
  REQUIRE(client->order_history(day, day));
  REQUIRE(client->order_history(day, day));
  const auto bearer = [&](std::size_t index) {
    for (const auto& [name, value] : script->sent_[index].headers_) {
      if (name == "Authorization") {
        return value.substr(7);
      }
    }
    return std::string();
  };
  const auto claims = [](const std::string& token) {
    const auto dot = token.find('.');
    return boost::json::parse(unbase64(token.substr(dot + 1, token.rfind('.') - dot - 1), true)).as_object();
  };
  CHECK(bearer(0).empty());
  const auto token = bearer(1);
  CHECK(claims(token).at("access_key").as_string() == "K");
  const std::string fields = "from=2026-03-02T04:59:59Z&to=2026-03-03T05:00:00Z&states[]=done&states[]=cancel";
  unsigned char digest[64];
  unsigned length = 0;
  REQUIRE(EVP_Digest(fields.data(), fields.size(), digest, &length, EVP_sha512(), nullptr) == 1);
  std::string hash;
  for (unsigned index = 0; index < length; ++index) {
    static constexpr char hex[] = "0123456789abcdef";
    hash += std::string(1, hex[digest[index] >> 4]) + hex[digest[index] & 0x0F];
  }
  CHECK(claims(token).at("query_hash").as_string() == hash);
  unsigned char mac[64];
  std::size_t written = 0;
  const std::string secret = "S3CRET";
  const auto message = token.substr(0, token.rfind('.'));
  REQUIRE(
    EVP_Q_mac(
      nullptr, "HMAC", nullptr, "SHA512", nullptr, secret.data(), secret.size(),
      reinterpret_cast<const unsigned char*>(message.data()), message.size(), mac, sizeof mac, &written
    ) != nullptr
  );
  CHECK(unbase64(token.substr(token.rfind('.') + 1), true) == std::string(reinterpret_cast<const char*>(mac), written));
  CHECK(claims(token).at("nonce") != claims(bearer(2)).at("nonce"));
}

TEST_CASE("a host with a budget paces its requests", "[hosts]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  const auto start = std::chrono::steady_clock::now();
  for (int index = 0; index < 3; ++index) {
    script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
    REQUIRE(client->quote(us("AAPL")));
  }
  CHECK(std::chrono::steady_clock::now() - start >= std::chrono::milliseconds(90));
}

// Calls: their keys, reads before placing, cases, environments and sides.

TEST_CASE("an order sends its host path headers by environment and side and a json body", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  script->add(200, R"({"result":"0","data":{"ord_no":"0002","org_no":"B2"}})");
  script->add(200, R"({"result":"0"})");
  REQUIRE(client->place(buy()));
  REQUIRE(client->place(order(
    "MSFT", atl::OrderSide::SELL, atl::OrderType::MARKET, "5", std::nullopt, atl::TimeInForce::IMMEDIATE_OR_CANCEL
  )));
  REQUIRE(client->cancel("B1:AAPL:0001"));
  REQUIRE(script->sent_.size() == 3);
  const auto& bought = script->sent_[0];
  CHECK(bought.origin_ == "https://api.sample.test");
  CHECK(bought.method_ == http::verb::post);
  CHECK(bought.target_ == "/v1/orders");
  const std::vector<Header> headers{
    {"Authorization", "Bearer T"}, {"X-Account", "A1"}, {"tr_id", "TB01"}, {"Content-Type", "application/json"}
  };
  CHECK(bought.headers_ == headers);
  CHECK(
    bought.body_ ==
    R"({"account":"ACC","code":"AAPL","side":"BUY","ord_type":"LMT","tif":"DAY","qty":"10","price":"101.5","memo":""})"
  );
  CHECK(without_auth(script->sent_[1].headers_)[0] == Header{"tr_id", "TS01"});
  CHECK(
    script->sent_[1].body_ ==
    R"({"account":"ACC","code":"MSFT","side":"SELL","ord_type":"MKT","tif":"IOC","qty":"5","memo":""})"
  );
  const auto& canceled = script->sent_[2];
  CHECK(canceled.method_ == http::verb::delete_);
  CHECK(canceled.target_ == "/v1/orders/0001?org_no=B1&code=AAPL&qty=0");
  CHECK(canceled.body_.empty());
  CHECK(without_auth(canceled.headers_).empty());

  auto paper = std::make_shared<Script>();
  auto demo = connect<sample::Operations>(paper, account<sample::Config>("demo"));
  paper->add(200, placed);
  REQUIRE(demo->place(buy()));
  CHECK(paper->sent_[0].origin_ == "https://paper.sample.test");
  CHECK(without_auth(paper->sent_[0].headers_)[0] == Header{"tr_id", "VB01"});
}

TEST_CASE("a path field is one escaped segment and a dot or empty one is refused", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  for (const char* symbol : {".", "..", ""}) {
    CHECK(outcome(client->quote(us(symbol))) == SendOutcome::REFUSED_LOCALLY);
  }
  CHECK(script->sent_.empty());
  script->add(200, R"({"result":"0","data":{"last":"412.5","vol":"100","at":"2026-03-02T14:59:00Z"}})");
  REQUIRE(client->quote(us("BRK/B")));
  CHECK(script->sent_[0].origin_ == "https://data.sample.test");
  CHECK(script->sent_[0].target_ == "/v1/quote/BRK%2FB");
}

TEST_CASE("after an order is sent only a listed refusal is one and any other failure is unknown", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->lose();
  const auto lost = client->place(buy());
  CHECK(outcome(lost) == SendOutcome::INDETERMINATE);
  CHECK(lost.error().category_ == atl::ErrorCategory::TRANSPORT);
  CHECK(script->sent_.size() == 1);
  const std::vector<std::pair<int, std::string>> unknown{
    {409, placed},
    {400, "<html>bad request</html>"},
    {400, R"({"result":"1","error":{"code":"E9999","message":"no"}})"},
    {401, R"({"result":"1","error":{"code":"AUTH","message":"expired"}})"},
  };
  for (const auto& [status, body] : unknown) {
    script->add(status, body);
    CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  }
  script->add(400, R"({"result":"1","error":{"code":"E1001","message":"declined"}})");
  CHECK(outcome(client->place(buy())) == SendOutcome::REJECTED);
  script->add(403, "");
  const auto gateway = client->place(buy());
  CHECK(outcome(gateway) == SendOutcome::REJECTED);
  CHECK(gateway.error().category_ == atl::ErrorCategory::HTTP);
  CHECK(gateway.error().http_status_ == 403);
  script->add(401, R"({"result":"1","error":{"code":"AUTH"}})");
  const auto read = client->holdings();
  REQUIRE(!read);
  CHECK(read.error().category_ == atl::ErrorCategory::AUTHENTICATION);

  auto other = std::make_shared<Script>();
  auto forms = forms_client(other);
  other->add(200, "<html>done</html>");
  CHECK(outcome(forms->place(buy())) == SendOutcome::INDETERMINATE);
  auto noted = account<variant::Config>();
  noted.options_.memo_ = "m";
  other->add(403, "");
  const auto unread = connect<variant::Operations>(other, noted)->place(buy());
  CHECK(outcome(unread) == SendOutcome::INDETERMINATE);
  CHECK(unread.error().category_ == atl::ErrorCategory::PROTOCOL);
}

TEST_CASE("an order reply repeats what was sent and a cancel sends the placed quantity", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  script->add(200, R"({"id":"A1","code":"AAPL","qty":"10.0","price":101.50})");
  script->add(200, R"({"id":"A2","code":"AAPL","qty":"10","price":"101.5","venue":"X"})");
  script->add(200, R"({"id":"A3","code":"MSFT","qty":"10","price":"101.5"})");
  script->add(200, R"({"id":"A9"})");
  script->add(200, R"({"id":"A1"})");
  REQUIRE(client->place(buy()));
  const auto venue = client->place(buy());
  CHECK(outcome(venue) == SendOutcome::INDETERMINATE);
  CHECK(venue.error().broker_code_ == "mismatched_reply");
  CHECK(!client->place(buy()));
  CHECK(!client->cancel("A1"));
  CHECK(client->cancel("A1"));
  CHECK(script->sent_.back().target_.find("left=10") != std::string::npos);
}

TEST_CASE("prices and series read their currency and buying power is priced in the listed ones", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"KRW"}]})");
  const auto quote = client->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().currency_ == atl::Currency::krw());
  const auto at = epoch_ms(script->now_);
  const auto row = [&](int minutes, const char* currency) {
    return R"({"t":)" + std::to_string(at - minutes * 60000) +
      R"(,"s":"AAPL","o":"1","h":"2","l":"1","c":"2","v":"5","cur":")" + currency + R"("})";
  };
  script->add(200, R"({"rows":[)" + row(10, "KRW") + "," + row(11, "KRW") + "]}");
  script->add(200, R"({"rows":[)" + row(10, "KRW") + "," + row(11, "USD") + "]}");
  const auto series = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2));
  REQUIRE(series);
  CHECK(series.value().currency_ == atl::Currency::krw());
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2)));
  script->add(
    200, R"({"balances":[{"asset":"KRW","free":"1"},{"asset":"EUR","free":"7"},{"asset":"KRW","free":"2.5"}]})"
  );
  script->add(200, R"({"balances":[{"asset":"EUR","free":"7"}]})");
  const auto won = client->buying_power(atl::Currency::krw());
  REQUIRE(won);
  CHECK(won.value().cash_.amount_ == atl::Decimal64::parse("2.5"));
  CHECK(won.value().cash_.currency_ == atl::Currency::krw());
  const auto none = client->buying_power(atl::Currency::usd());
  REQUIRE(none);
  CHECK(none.value().cash_.amount_ == atl::Decimal64());
  const auto euro = client->buying_power(atl::Currency("EUR"));
  REQUIRE(!euro);
  CHECK(euro.error().broker_code_ == "unsupported_currency");
  CHECK(script->sent_.size() == 5);
}

TEST_CASE("holdings cover the whole holding only where the spec says so", "[calls]") {
  auto script = std::make_shared<Script>();
  const std::string rows = R"({"result":"0","data":{"rows":[{"code":"AAPL","qty":"10","sellable":"10","avg":"100"}]}})";
  script->add(200, rows);
  script->add(200, rows);
  const auto stated = sample_client(script)->holdings();
  const auto unstated = variant_client(script)->holdings();
  REQUIRE(stated);
  REQUIRE(unstated);
  using Coverage = atl::SellableBasis::Coverage;
  using Resting = atl::SellableBasis::RestingTreatment;
  CHECK(stated.value().sellable_basis_.coverage_ == Coverage::WHOLE_HOLDING);
  CHECK(stated.value().sellable_basis_.resting_ == Resting::DEDUCT);
  CHECK(unstated.value().sellable_basis_.coverage_ == Coverage::UNESTABLISHED);
  CHECK(unstated.value().sellable_basis_.resting_ == Resting::UNESTABLISHED);
}

TEST_CASE("an incomplete listing sends nothing", "[calls]") {
  auto script = std::make_shared<Script>();
  CHECK(incomplete(variant_client(script)->order_history(day, day)));
  CHECK(script->sent_.empty());
}

TEST_CASE("a bar call case is chosen by interval today and environment and states its stamp", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"rows":[{"t":1772323200000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})");
  script->add(200, R"({"rows":[{"t":1772323200000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})");
  auto daily = bars_of(atl::BarInterval{1, atl::BarUnit::DAY}, 1);
  daily.adjusted_ = true;
  REQUIRE(client->bars(daily));
  daily.before_ = noon() - std::chrono::hours(72);
  const auto earlier = client->bars(daily);
  REQUIRE(earlier);
  CHECK(earlier.value().stamp_ == atl::BarStamp::CLOSE);
  CHECK(!earlier.value().adjusted_);
  CHECK(script->sent_[0].target_.rfind("/today?", 0) == 0);
  CHECK(script->sent_[1].target_.rfind("/daily?", 0) == 0);

  auto paper = std::make_shared<Script>();
  auto demo = forms_client(paper, "demo");
  paper->add(200, R"({"data":[{"code":"XAAPL","last":"1"}]})");
  REQUIRE(demo->quote(us("AAPL")));
  CHECK(paper->sent_[0].origin_ == "https://demo.forms.test");
  CHECK(paper->sent_[0].target_.rfind("/demo/quote?", 0) == 0);
}

TEST_CASE("bar rows are skipped or lack their open or are still forming or later and come newest first", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200,
    R"({"rows":[{"t":1772467170000,"o":"1","h":"2","l":"1","c":"2","v":"9"},{"t":""},)"
    R"({"t":1772467080000,"o":"1","h":"2","l":"1","c":"2","v":"9","m":"Y"},)"
    R"({"t":1772467020000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})"
  );
  const auto series = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2));
  REQUIRE(series);
  REQUIRE(series.value().bars_.size() == 2);
  CHECK(series.value().bars_[0].open_);
  CHECK(!series.value().bars_[1].open_);
  CHECK(series.value().bars_[1].timestamp_ == noon() - std::chrono::seconds(120));
  script->add(
    200,
    R"({"rows":[{"t":1772460000000,"o":"1","h":"2","l":"1","c":"2","v":"9"},)"
    R"({"t":1772460060000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})"
  );
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2)));
  auto bounded = bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1);
  bounded.before_ = noon() - std::chrono::seconds(120);
  script->add(
    200,
    R"({"rows":[{"t":1772467110000,"o":"1","h":"2","l":"1","c":"2","v":"9"},)"
    R"({"t":1772467020000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})"
  );
  const auto earlier = client->bars(bounded);
  REQUIRE(earlier);
  REQUIRE(earlier.value().bars_.size() == 1);
  CHECK(earlier.value().bars_[0].timestamp_ == noon() - std::chrono::seconds(180));
}

TEST_CASE("a bar of 45 minutes is asked for and dropped until it is over", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  const auto interval = atl::BarInterval{45, atl::BarUnit::MINUTE};
  const auto row = [&](int minutes) {
    return R"({"t":)" + std::to_string(epoch_ms(script->now_) - minutes * 60000) +
      R"(,"o":"1","h":"2","l":"1","c":"2","v":"9"})";
  };
  script->add(200, R"({"rows":[)" + row(44) + "," + row(89) + "]}");
  const auto series = client->bars(bars_of(interval, 1));
  REQUIRE(series);
  CHECK(series.value().interval_ == interval);
  CHECK(script->sent_[0].target_.rfind("/minutes?", 0) == 0);
  REQUIRE(series.value().bars_.size() == 1);
  CHECK(series.value().bars_[0].timestamp_ == noon() - std::chrono::minutes(89));
  CHECK(!client->bars(bars_of(atl::BarInterval{44, atl::BarUnit::MINUTE}, 1)));
  using Caps = atl::BrokerCaps<forms::Client>;
  CHECK(Caps::supports_interval(interval));
  CHECK_FALSE(Caps::supports_interval({44, atl::BarUnit::MINUTE}));
}

TEST_CASE("holding rows are checked unique required and failed and then skipped or kept", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  script->add(
    200,
    R"({"rows":[{"asset":"KRW","free":"1"},{"asset":"MSFT","free":"0"},{"asset":"aapl","free":"1"},)"
    R"({"asset":"AAPL","free":"2","locked":"1","unit":"KRW","avg":"5"},{"asset":"IBM","free":"1","unit":"USD","avg":"7"}]})"
  );
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().positions_.size() == 2);
  CHECK(held.value().positions_[0].instrument_.symbol_ == "KRW-AAPL");
  CHECK(held.value().positions_[0].quantity_ == atl::Decimal64::parse("3"));
  CHECK(held.value().positions_[0].average_purchase_price_ == atl::Decimal64::parse("5"));
  CHECK(held.value().positions_[1].average_purchase_price_ == atl::Decimal64());
  for (
    const char* rows :
    {R"([{"asset":"KRW","free":"1"},{"asset":"KRW","free":"1"}])", R"([{"asset":"SHRT","free":"1"}])",
      R"([{"free":"1"}])", R"([{"asset":"AAPL","locked":"1"}])"}
  ) {
    script->add(200, std::string(R"({"rows":)") + rows + "}");
    CHECK(!client->holdings());
  }
}

TEST_CASE("history rows are kept unique and required and read their words and the day asked", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  const std::string order = R"("code":"AAPL","lbl":"BUY","ord":"00","tif":"G","hm":"093000")";
  script->add(
    200,
    R"({"rows":[{"id":"1",)" + order + R"(,"qty":"5","st":"done","amt":"9","status":"R"},{"id":"2",)" + order +
      R"(,"qty":"5","st":"wait"},{"id":"3",)" + order + R"(,"done":"4","st":"done"}]})"
  );
  script->add(200, "{}");
  script->add(
    200,
    R"({"rows":[{"id":"1",)" + order + R"(,"st":"done","qty":"5"},{"id":"1",)" + order + R"(,"st":"done","qty":"5"}]})"
  );
  script->add(200, R"({"rows":[{"id":"1",)" + order + R"(,"qty":"5"}]})");
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 2);
  const auto& first = history.value().orders_[0];
  CHECK(first.status_ == atl::OrderStatus::REJECTED);
  CHECK(first.order_amount_ == atl::Decimal64::parse("9"));
  CHECK(!first.ordered_date_assumed_);
  CHECK(first.ordered_at_ == std::chrono::system_clock::time_point(std::chrono::seconds(1772461800)));
  CHECK(history.value().orders_[1].quantity_ == atl::Decimal64::parse("4"));
  const auto none = client->order_history(day, day);
  REQUIRE(none);
  CHECK(none.value().orders_.empty());
  CHECK(!client->order_history(day, day));
  CHECK(!client->order_history(day, day));
  script->add(200, R"({"rows":null})");
  const auto null = client->order_history(day, day);
  REQUIRE(null);
  CHECK(null.value().orders_.empty());
  const auto sent = script->sent_.size();
  CHECK(outcome(client->order_history(day, atl::Date{2026, 3, 3})) == SendOutcome::REFUSED_LOCALLY);
  CHECK(script->sent_.size() == sent);
}

TEST_CASE("a listed order's status comes from the first rule that holds", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  const auto row = [](const char* id, const char* extra) {
    return std::string(R"({"id":")") + id +
      R"(","code":"AAPL","lbl":"BUY","ord":"00","tif":"G","qty":"5","st":"done")" + extra + "}";
  };
  script->add(
    200,
    R"({"rows":[)" + row("1", R"(,"cx":"X")") + "," + row("2", R"(,"cx":"C","done":"5","left":"0")") + "," +
      row("3", R"(,"cx":"N","done":"5","left":"0")") + "," + row("4", R"(,"done":"2","left":"3")") + "," +
      row("5", "") + "]}"
  );
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 5);
  using Status = atl::OrderStatus;
  CHECK(history.value().orders_[0].status_ == Status::CANCEL_REJECTED);
  CHECK(history.value().orders_[1].status_ == Status::CANCELED);
  CHECK(history.value().orders_[2].status_ == Status::FILLED);
  CHECK(history.value().orders_[3].status_ == Status::PARTIAL_FILLED);
  CHECK(history.value().orders_[4].status_ == Status::PENDING);
}

TEST_CASE("a placement takes only the words its tables map and the fields it sends", "[calls]") {
  auto script = std::make_shared<Script>();
  const auto refused = [](const auto& client, const atl::OrderRequest& placed) {
    const auto result = client->place(placed);
    return !result && outcome(result) == SendOutcome::REFUSED_LOCALLY &&
      result.error().broker_code_ == "order_unsupported";
  };
  auto sample = sample_client(script);
  auto kill = buy();
  kill.time_in_force_ = atl::TimeInForce::FILL_OR_KILL;
  CHECK(refused(sample, kill));
  auto noted = account<variant::Config>();
  noted.options_.memo_ = "m";
  auto variant = connect<variant::Operations>(script, noted);
  CHECK(refused(variant, order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "1", std::nullopt)));
  CHECK(refused(variant, order("AAPL", atl::OrderSide::SELL, atl::OrderType::LIMIT, "1", "100")));
  CHECK(refused(variant_client(script), buy()));
  auto sided = account<sideless::Config>();
  CHECK(refused(connect<sideless::Operations>(script, sided), buy()));
  static_assert(!atl::BrokerCaps<atl::adapter::BasicBroker<sideless::Operations>>::has_buying_power);
  CHECK(script->sent_.empty());
  CHECK(script->tokens_.empty());
  script->add(200, placed);
  script->add(200, placed);
  REQUIRE(variant->place(buy()));
  sided.options_.memo_ = "m";
  REQUIRE(connect<sideless::Operations>(script, sided)->place(buy()));
  CHECK(script->sent_[0].body_.find(R"("tif":"DAYm")") != std::string::npos);
  CHECK(without_auth(script->sent_[1].headers_)[0] == Header{"tr_id", "TB01m"});
}

TEST_CASE("an order's numbers venue and login are checked before sending", "[calls]") {
  auto script = std::make_shared<Script>();
  auto settings = keyed<strict::Config>();
  settings.login_.pin_ = "12a4";
  auto client = connect<strict::Operations>(script, settings);
  const auto refused = [&](const atl::OrderRequest& placed) {
    return outcome(client->place(placed)) == SendOutcome::REFUSED_LOCALLY;
  };
  const auto limit = [](std::string quantity, std::string price) {
    return order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, std::move(quantity), std::move(price));
  };
  CHECK(refused(limit("10", "101.5")));
  settings.login_.pin_ = "1234";
  client = connect<strict::Operations>(script, settings);
  CHECK(refused(limit("1.5", "101.5")));
  auto written = limit("10", "101.5");
  written.quantity_ = atl::Decimal64(100, 1);
  CHECK(refused(written));
  CHECK(refused(limit("0", "101.5")));
  CHECK(refused(limit("10", "101.505")));
  CHECK(refused(limit("10", "0")));
  CHECK(refused(limit("1000", "101.5")));
  CHECK(refused(limit("1", "5")));
  CHECK(refused(order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "1", std::nullopt)));
  CHECK(refused(order("AAPL", atl::OrderSide::SELL, atl::OrderType::MARKET, "1", "101.5")));
  auto routed = limit("10", "101.5");
  routed.venue_ = atl::Venue::NXT;
  CHECK(refused(routed));
  // Straight to the client, past the session's own guards.
  atl::adapter::BasicBroker<strict::Operations> direct(
    strict::Operations(
      settings,
      [script](const auto& request) {
        return script->answer(request);
      },
      [script] {
        return script->now_;
      }
    ),
    noon
  );
  const auto unsent = [&](auto set, const char* code) {
    auto instructed = limit("10", "101.5");
    set(instructed);
    const auto result = direct.place(instructed);
    REQUIRE(!result);
    CHECK(result.error().broker_code_ == code);
  };
  unsent(
    [](atl::OrderRequest& o) {
      o.trigger_price_ = atl::Decimal64::parse("100");
    },
    "invalid_trigger_price"
  );
  unsent(
    [](atl::OrderRequest& o) {
      o.client_order_id_ = "c1";
    },
    "client_order_id_unsupported"
  );
  unsent(
    [](atl::OrderRequest& o) {
      o.notional_ = atl::Decimal64::parse("1000");
    },
    "unsupported_notional"
  );
  unsent(
    [](atl::OrderRequest& o) {
      o.session_ = atl::OrderSession::PRE_MARKET;
    },
    "session_unsupported"
  );
  const auto none = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 0));
  REQUIRE(!none);
  CHECK(none.error().broker_code_ == "invalid_count");
  CHECK(script->sent_.empty());
  script->add(200, R"({"id":"A1","code":"AAPL","qty":"10","price":"101.5"})");
  REQUIRE(client->place(limit("10", "101.5")));
  CHECK(script->sent_[0].body_.find(R"("pin":"1234")") != std::string::npos);
}

TEST_CASE("reads before placing and an instrument's require hold or refuse", "[calls]") {
  auto script = std::make_shared<Script>();
  auto client = connect<ahead::Operations>(script, keyed<ahead::Config>());
  const std::string asset = R"({"symbol":"AAPL","tradable":true,"exchange":"NYSE"})";
  const auto sell = order("AAPL", atl::OrderSide::SELL, atl::OrderType::LIMIT, "10", "101.5");
  script->add(200, asset);
  script->add(200, R"({"side":"long","qty":"10"})");
  script->add(200, R"({"clocks":[{"market":{"mic":"XNYS"},"phase":"core"}]})");
  script->add(200, R"({"id":"1"})");
  REQUIRE(client->place(sell));
  REQUIRE(script->sent_.size() == 4);
  CHECK(script->sent_[0].target_ == "/assets/AAPL");
  CHECK(script->sent_[2].target_ == "/clock?markets=XNYS");
  const auto unsent = [&](const auto& result, const char* code) {
    REQUIRE(!result);
    CHECK(!result.error().reached_broker_);
    CHECK(result.error().broker_code_ == code);
  };
  script->add(404, "{}");
  unsent(client->place(buy()), "instrument_not_listed");
  script->add(200, asset);
  script->add(200, R"({"side":"long","qty":"9"})");
  unsent(client->place(sell), "position_refused");
  script->add(200, R"({"symbol":"AAPL","tradable":false,"exchange":"NYSE"})");
  unsent(client->place(buy()), "asset_refused");
  script->add(200, R"({"symbol":"AAPL","tradable":"true","exchange":"NYSE"})");
  unsent(client->place(buy()), "asset_refused");
  script->add(200, asset);
  script->add(200, R"({"clocks":[{"market":{"mic":"XNYS"},"phase":"closed"}]})");
  const auto closed = client->place(buy());
  unsent(closed, "clock_refused");
  CHECK(closed.error().category_ == atl::ErrorCategory::CANCELLED);
  script->add(500, "{}");
  const auto lost = client->place(buy());
  REQUIRE(!lost);
  CHECK(!lost.error().reached_broker_);
  CHECK(script->sent_.size() == 12);
  script->add(200, asset);
  CHECK(client->instrument(us("AAPL")));
  for (
    const auto& [body, code, category] : std::vector<std::tuple<std::string, std::string, atl::ErrorCategory>>{
      {R"({"symbol":"MSFT","tradable":true,"exchange":"NYSE"})", "instrument_mismatch", atl::ErrorCategory::PROTOCOL},
      {R"({"symbol":"AAPL","tradable":"true","exchange":"NYSE"})", "instrument_unreadable",
        atl::ErrorCategory::PROTOCOL},
      {R"({"symbol":"AAPL","tradable":true,"exchange":"OTC"})", "instrument_not_listed",
        atl::ErrorCategory::INVALID_ARGUMENT},
    }
  ) {
    script->add(200, body);
    const auto refused = client->instrument(us("AAPL"));
    REQUIRE(!refused);
    CHECK(refused.error().broker_code_ == code);
    CHECK(refused.error().category_ == category);
  }
}

// Templates and value tables.

TEST_CASE("a quote sends the time of the call and reads an index step and the symbol asked", "[templates]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"data":[{"code":"XAAPL","last":"-101.5","vol":"0"}]})");
  script->add(200, R"({"data":[{"code":"XMSFT","last":"1","vol":"5"}]})");
  script->add(200, R"({"data":[{"code":5,"last":"1"}]})");
  const auto quote = client->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("101.5"));
  CHECK(!quote.value().volume_);
  CHECK(!client->quote(us("AAPL")));
  CHECK(client->quote(us("AAPL")));
  CHECK(script->sent_[0].target_ == "/quote?code=XAAPL&ts=1772467200000");
}

TEST_CASE("bars ask for what a page still wants before a bound that falls back to now", "[templates]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  const auto bar = [](std::string t) {
    return R"({"t":)" + t + R"(,"o":"1","h":"2","l":"1","c":"2","v":"9"})";
  };
  script->add(200, R"({"rows":[)" + bar("1772460060000") + "," + bar("1772460000000") + "]}");
  script->add(200, R"({"rows":[)" + bar("1772459940000") + "]}");
  auto query = bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 3);
  query.page_through_ = true;
  const auto series = client->bars(query);
  REQUIRE(series);
  CHECK(series.value().bars_.size() == 3);
  REQUIRE(script->sent_.size() == 2);
  const std::string bound = "&to=2026-03-02T15%3A59%3A59Z&day=20251122";
  CHECK(script->sent_[0].target_ == "/bars?code=AAPL&count=3" + bound);
  CHECK(script->sent_[1].target_ == "/bars?code=AAPL&count=2" + bound + "&until=1772460000000");
}

TEST_CASE("a history range is sent as the market's instants and a list repeats its key", "[templates]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"rows":[]})");
  script->add(200, R"({"rows":[]})");
  REQUIRE(client->order_history(day, day));
  REQUIRE(client->order_history(atl::Date{2026, 7, 1}, atl::Date{2026, 7, 2}));
  REQUIRE(script->sent_.size() == 2);
  const std::string states = "&states[]=done&states[]=cancel";
  CHECK(script->sent_[0].target_ == "/history?from=2026-03-02T04%3A59%3A59Z&to=2026-03-03T05%3A00%3A00Z" + states);
  CHECK(script->sent_[1].target_ == "/history?from=2026-07-01T03%3A59%3A59Z&to=2026-07-03T04%3A00%3A00Z" + states);
}

TEST_CASE("a placement sends pair codes omitted words fields by order type and a flag", "[templates]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"id":"1"})");
  script->add(200, R"({"id":"2"})");
  script->add(200, R"({"id":"3"})");
  auto large = buy();
  large.confirm_high_value_ = true;
  REQUIRE(client->place(large));
  REQUIRE(client->place(
    order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, "10", "101.5", atl::TimeInForce::IMMEDIATE_OR_CANCEL)
  ));
  REQUIRE(client->place(
    order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "3", std::nullopt, atl::TimeInForce::IMMEDIATE_OR_CANCEL)
  ));
  CHECK(
    outcome(client->place(
      order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, "10", "101.5", atl::TimeInForce::FILL_OR_KILL)
    )) == SendOutcome::REFUSED_LOCALLY
  );
  REQUIRE(script->sent_.size() == 3);
  CHECK(script->sent_[0].body_ == R"({"code":"AAPL","side":"B","ord":"00","qty":"10","price":"101.5","confirm":true})");
  CHECK(script->sent_[1].body_ == R"({"code":"AAPL","side":"B","ord":"11","tif":"IOC","qty":"10","price":"101.5"})");
  CHECK(script->sent_[2].body_ == R"({"code":"AAPL","side":"B","ord":"02","qty":"3"})");
}

TEST_CASE("a reply's code reads through a label a read-only code and a list code", "[values]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200,
    R"({"rows":[{"id":"1","code":"AAPL","lbl":"+BUY","ord":"11","tif":"X","qty":"1","at":1772409600000},)"
    R"({"id":"2","code":"AAPL","lbl":"SELL now","ord":"01","tif":"G","qty":"1","at":1772413200000}]})"
  );
  script->add(200, R"({"rows":[]})");
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 2);
  const auto& first = history.value().orders_[0];
  const auto& second = history.value().orders_[1];
  CHECK(first.side_ == atl::OrderSide::BUY);
  CHECK(first.type_ == atl::OrderType::LIMIT);
  CHECK(first.time_in_force_ == atl::TimeInForce::IMMEDIATE_OR_CANCEL);
  CHECK(second.side_ == atl::OrderSide::SELL);
  CHECK(second.type_ == atl::OrderType::MARKET);
  CHECK(second.time_in_force_ == atl::TimeInForce::UNKNOWN);
  CHECK(script->sent_[1].target_.find("&until=1772413200000") != std::string::npos);
}

// Replies: [response], paths, words, refusals, references and pages.

TEST_CASE("an envelope reads a later code field of its own JSON kind and may lack its success field", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  script->add(200, R"({"rc":"1","data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
  script->add(400, R"({"err":7})");
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
  CHECK(!client->quote(us("AAPL")));
  const auto refused = client->quote(us("AAPL"));
  REQUIRE(!refused);
  CHECK(refused.error().broker_code_ == "7");
  CHECK(client->quote(us("AAPL")));
  script->add(200, R"({"rc":0,"data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
  CHECK(!client->quote(us("AAPL")));
  script->add(200, R"({"rc":"2"})");
  const auto busy = client->place(buy());
  REQUIRE(!busy);
  CHECK(busy.error().category_ == atl::ErrorCategory::RATE_LIMIT);
  CHECK(busy.error().retry_after_ == std::chrono::seconds(4));
  CHECK(busy.error().http_status_ == 0);
}

TEST_CASE("a throttled reply states its wait in a header its message or by its rule", "[replies]") {
  const auto wait = [](int status, std::string body, std::vector<Header> headers) {
    auto script = std::make_shared<Script>();
    script->add(status, std::move(body), std::move(headers));
    const auto result = forms_client(script)->quote(us("AAPL"));
    REQUIRE(!result);
    CHECK(result.error().category_ == atl::ErrorCategory::RATE_LIMIT);
    return result.error().retry_after_;
  };
  CHECK(wait(429, "{}", {{"Retry-After", "7"}}) == std::chrono::seconds(7));
  CHECK(wait(403, R"({"code":"SLOW"})", {}) == std::chrono::seconds(2));
  CHECK(!wait(429, "{}", {}));
  CHECK(!wait(429, "{}", {{"Retry-After", "0"}}));
  CHECK(wait(403, R"({"code":"SLOW","msg":"wait 1분 30초"})", {{"Retry-After", "0"}}) == std::chrono::seconds(90));
  CHECK(wait(403, R"({"code":"SLOW","msg":"wait 1s"})", {{"Retry-After", "5"}}) == std::chrono::seconds(5));
  CHECK(wait(429, "Retry in 120 seconds", {}) == std::chrono::seconds(120));
  CHECK(!wait(429, R"({"detail":"Retry in 120 seconds"})", {}));
  CHECK(!wait(429, "{}", {{"Retry-After", "5 seconds"}}));
  auto ordering = std::make_shared<Script>();
  ordering->add(401, R"({"code":"SLOW"})", {{"Retry-After", "9"}});
  const auto slow = forms_client(ordering)->place(buy());
  REQUIRE(!slow);
  CHECK(slow.error().retry_after_ == std::chrono::seconds(9));

  auto script = std::make_shared<Script>();
  const auto now = std::chrono::duration_cast<std::chrono::seconds>(script->now_.time_since_epoch()).count();
  script->add(429, "{}", {{"X-RateLimit-Reset", std::to_string(now + 30)}});
  script->add(429, R"({"msg":"wait 2 minutes"})", {{"X-RateLimit-Reset", std::to_string(now + 30)}});
  const auto result = strict_client(script)->quote(us("AAPL"));
  REQUIRE(!result);
  CHECK(result.error().retry_after_ == std::chrono::seconds(30));
  CHECK(strict_client(script)->quote(us("AAPL")).error().retry_after_ == std::chrono::seconds(120));
}

TEST_CASE("a throttled order reply holds its host's budget for the wait only where the spec paces it", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  const auto now = std::chrono::duration_cast<std::chrono::seconds>(script->now_.time_since_epoch()).count();
  const auto quoted = [&] {
    script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
    const auto start = std::chrono::steady_clock::now();
    REQUIRE(client->quote(us("AAPL")));
    return std::chrono::steady_clock::now() - start;
  };
  script->add(403, R"({"code":"SLOW"})");
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  CHECK(quoted() < std::chrono::milliseconds(500));
  script->add(429, "{}", {{"X-RateLimit-Reset", std::to_string(now + 1)}});
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  CHECK(quoted() >= std::chrono::milliseconds(900));
  script->add(429, "{}");
  const auto unstated = client->place(buy());
  CHECK(outcome(unstated) == SendOutcome::INDETERMINATE);
  CHECK(unstated.error().retry_after_ == std::chrono::seconds(1));
  script->add(429, "");
  CHECK(client->place(buy()).error().retry_after_ == std::chrono::seconds(1));
}

TEST_CASE("a code is cut from the message text", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = connect<ahead::Operations>(script, keyed<ahead::Config>());
  const std::string asset = R"({"symbol":"AAPL","tradable":true,"exchange":"NYSE"})";
  const std::string open = R"({"clocks":[{"market":{"mic":"XNYS"},"phase":"core"}]})";
  for (const char* message : {R"x({"msg":"[2000](E1:no funds)"})x", R"x({"msg":"[2000](E1:no funds"})x"}) {
    script->add(200, asset);
    script->add(200, open);
    script->add(400, message);
  }
  const auto declined = client->place(buy());
  CHECK(outcome(declined) == SendOutcome::REJECTED);
  CHECK(declined.error().broker_code_ == "E1");
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
}

TEST_CASE("a row pick takes its first row and an index past the end or another container fails", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"result":[{"ticker":"MSFT","name":"M"},{"ticker":"AAPL","name":"Apple"},{"ticker":"AAPL"}]})");
  script->add(200, R"({"result":[{"ticker":"MSFT","name":"M"}]})");
  script->add(200, R"({"data":[]})");
  const auto listed = client->instrument(us("AAPL"));
  REQUIRE(listed);
  CHECK(listed.value().name_ == "Apple");
  const auto missing = client->instrument(us("AAPL"));
  REQUIRE(!missing);
  CHECK(missing.error().broker_code_ == "instrument_not_listed");
  CHECK(missing.error().reached_broker_);
  const auto empty = client->quote(us("AAPL"));
  REQUIRE(!empty);
  CHECK(empty.error().category_ == atl::ErrorCategory::PROTOCOL);
  CHECK(empty.error().message_.find("not what the spec reads") != std::string::npos);

  auto other = std::make_shared<Script>();
  other->add(200, R"({"result":"0","data":[{"name":"Apple","lot":"1","tick":"0.01"}]})");
  const auto shaped = sample_client(other)->instrument(us("AAPL"));
  REQUIRE(!shaped);
  CHECK(shaped.error().category_ == atl::ErrorCategory::PROTOCOL);
}

TEST_CASE("numbers are read exactly as written", "[replies]") {
  auto script = std::make_shared<Script>();
  script->add(200, R"({"result":"0","data":{"last":1234567.123456789,"vol":1.5E-4,"at":"2026-03-02T14:59:00Z"}})");
  const auto quote = sample_client(script)->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("1234567.123456789"));
  CHECK(quote.value().volume_ == atl::Decimal64::parse("0.00015"));
}

TEST_CASE("number forms stack and a word may be optional or required", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  script->add(200, R"({"data":[{"code":"XAAPL","last":"-0","cur":"USD"}]})");
  script->add(200, R"({"data":[{"code":"XAAPL","last":"-101.5","cur":"USD"}]})");
  CHECK(!client->quote(us("AAPL")));
  const auto quote = client->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("101.5"));
  const auto at = epoch_ms(script->now_ - std::chrono::minutes(10));
  const auto bar = [&](const char* symbol, const char* open) {
    return std::string(R"({"rows":[{"t":)") + std::to_string(at) + R"(,"s":)" + symbol + open +
      R"("h":"2","l":"1","c":"2","v":"5","cur":"USD"}]})";
  };
  script->add(200, bar(R"("AAPL")", R"(,"o":"-1.5",)"));
  script->add(200, bar(R"("AAPL")", ","));
  script->add(200, bar("null", R"(,"o":"1",)"));
  const auto signed_open = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1));
  REQUIRE(signed_open);
  CHECK(signed_open.value().bars_.at(0).open_ == atl::Decimal64::parse("1.5"));
  const auto no_open = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1));
  REQUIRE(no_open);
  CHECK(!no_open.value().bars_.at(0).open_);
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1)));
}

TEST_CASE("fields of one word add up and a symbol form adds text", "[replies]") {
  auto script = std::make_shared<Script>();
  script->add(200, R"({"rows":[{"asset":"BTC","free":"1.5","locked":"2"}]})");
  const auto held = forms_client(script)->holdings();
  REQUIRE(held);
  REQUIRE(held.value().positions_.size() == 1);
  const auto& position = held.value().positions_[0];
  CHECK(position.instrument_.symbol_ == "KRW-BTC");
  CHECK(position.quantity_ == atl::Decimal64::parse("3.5"));
  CHECK(position.sellable_quantity_ == atl::Decimal64::parse("1.5"));
}

TEST_CASE("a refusal states its kind and holds by environment and by a field's kind", "[refusals]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  const auto place = [&](int status, std::string body) {
    script->add(status, std::move(body));
    return client->place(buy());
  };
  const auto login = place(401, "<html>");
  REQUIRE(!login);
  CHECK(login.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  CHECK(login.error().http_status_ == 401);
  CHECK(place(401, R"({"code":"L"})").error().category_ == atl::ErrorCategory::AUTHENTICATION);
  CHECK(place(401, R"({"code":"SLOW"})").error().category_ == atl::ErrorCategory::RATE_LIMIT);
  CHECK(place(409, R"({"code":"X"})").error().opposing_order_pending_);
  CHECK(place(409, "<html>").error().category_ == atl::ErrorCategory::HTTP);
  const auto declined = place(400, R"({"code":"E1","qty":"00"})");
  CHECK(outcome(declined) == SendOutcome::REJECTED);
  CHECK(declined.error().category_ == atl::ErrorCategory::INVALID_ARGUMENT);
  CHECK(outcome(place(400, R"({"code":"E1","qty":0})")) == SendOutcome::INDETERMINATE);
  CHECK(outcome(place(400, R"({"code":"U1"})")) == SendOutcome::INDETERMINATE);
  CHECK(outcome(place(400, R"({"code":"E9"})")) == SendOutcome::INDETERMINATE);
  CHECK(outcome(place(404, R"({"msg":"404"})")) == SendOutcome::REJECTED);
  CHECK(outcome(place(404, R"({"msg":"","data":[]})")) == SendOutcome::INDETERMINATE);
  CHECK(outcome(place(404, R"({"msg":1.5})")) == SendOutcome::INDETERMINATE);
  CHECK(outcome(place(404, R"({"msg":"x","data":5})")) == SendOutcome::REJECTED);
  CHECK(outcome(place(404, R"({"msg":"x","data":"5"})")) == SendOutcome::INDETERMINATE);
  CHECK(outcome(place(404, R"({"msg":"x","data":"0b9a4f3c-1d2e-4f5a-8b6c-7d8e9f0a1b2c"})")) == SendOutcome::REJECTED);
  CHECK(outcome(place(404, R"({"msg":"x","data":"bad"})")) == SendOutcome::INDETERMINATE);
  script->add(403, R"({"code":"SLOW"})");
  CHECK(client->quote(us("AAPL")).error().category_ == atl::ErrorCategory::RATE_LIMIT);

  auto paper = std::make_shared<Script>();
  paper->add(400, R"({"code":"E9"})");
  CHECK(outcome(forms_client(paper, "demo")->place(buy())) == SendOutcome::REJECTED);
}

TEST_CASE("an acknowledgement lets a refusal hold only where every refusal's field is empty", "[refusals]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  const auto cancel = [&](int status, const std::string& body) {
    script->add(status, body);
    return outcome(client->cancel("B1:AAPL:0001"));
  };
  const std::string too_late = R"({"result":"9","error":{"code":"E2001","message":"too late"},"data":)";
  for (const char* data : {R"({"qty":""})", R"({"qty":"000"})", R"({"qty":0})", R"({"qty":0.0})", R"({})"}) {
    CHECK(cancel(200, too_late + data + "}") == SendOutcome::REJECTED);
  }
  for (
    const char* data :
    {R"({"qty":true})", R"({"qty":null})", R"({"qty":[]})", R"({"qty":"5"})", R"({"qty":5})", R"("x")",
      R"([{"qty":0}])", "7"}
  ) {
    CHECK(cancel(200, too_late + data + "}") == SendOutcome::INDETERMINATE);
  }
  CHECK(cancel(404, R"({"result":"1","error":{"code":"E2002"},"data":{"qty":"1"}})") == SendOutcome::INDETERMINATE);
  CHECK(cancel(403, R"({"data":{"qty":"1"}})") == SendOutcome::INDETERMINATE);
  CHECK(cancel(404, R"({"result":"1","error":{"code":"E2002"},"data":{"qty":""}})") == SendOutcome::REJECTED);
  CHECK(cancel(403, "<html>forbidden</html>") == SendOutcome::REJECTED);
}

TEST_CASE("a cancel succeeds on an empty body where its call says so and needs the words it reads", "[refusals]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"id":"1"})");
  script->add(204, "{}");
  script->add(204, "");
  REQUIRE(client->place(buy()));
  CHECK(!client->cancel("1"));
  CHECK(client->cancel("1"));

  auto paper = std::make_shared<Script>();
  auto demo = forms_client(paper, "demo");
  paper->add(200, R"({"id":"1"})");
  paper->add(200, R"({"id":""})");
  paper->add(200, R"({"id":"1"})");
  REQUIRE(demo->place(buy()));
  const auto blank = demo->cancel("1");
  REQUIRE(!blank);
  CHECK(blank.error().category_ == atl::ErrorCategory::PROTOCOL);
  CHECK(demo->cancel("1"));

  auto other = std::make_shared<Script>();
  auto any = signed_client<jwt::Operations, jwt::Config>(other, "S3CRET");
  other->add(200, R"({"id":"1"})");
  other->add(204, "accepted");
  REQUIRE(any->place(buy()));
  CHECK(any->cancel("1"));
}

TEST_CASE("a reference is composed of its parts as written and splits back for a cancel", "[references]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  script->add(200, page({row(R"("0001")", "AAPL", "4"), row("7", "AAPL"), row("7", "MSFT"), row(R"(" 45 ")", "AAPL")}));
  script->add(200, page({row(R"("0001")", "AAPL")}, R"("more":"N",)"));
  script->add(200, R"({"result":"0"})");
  const auto bought = client->place(buy());
  REQUIRE(bought);
  const auto& reference = bought.value().ack_.order_id_;
  CHECK(reference == "B1:AAPL:0001");
  const auto working = client->working_orders();
  REQUIRE(working);
  const auto& orders = working.value().orders_;
  REQUIRE(orders.size() == 4);
  CHECK(orders[0].ref_.primary_ == reference);
  CHECK(orders[0].order_.execution_.filled_quantity_ == atl::Decimal64::parse("4"));
  CHECK(orders[1].ref_.primary_ == "B1:AAPL:7");
  CHECK(orders[2].ref_.primary_ == "B1:MSFT:7");
  CHECK(orders[3].ref_.primary_ == "B1:AAPL: 45 ");
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  CHECK(history.value().orders_.at(0).order_id_ == reference);
  REQUIRE(client->cancel(reference));
  CHECK(script->sent_[3].target_ == "/v1/orders/0001?org_no=B1&code=AAPL&qty=0");
}

TEST_CASE(
  "a header flag pages on with what it carries and ends only on a last flag and bars resume where it offers more",
  "[pages]"
) {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}), {{"Cont-YN", "Y"}, {"Next-Key", "K1"}});
  script->add(200, page({row("2", "MSFT")}), {{"CONT-YN", "N"}});
  script->add(200, page({row("3", "AAPL")}));
  const auto listed = client->working_orders();
  REQUIRE(listed);
  CHECK(listed.value().orders_.size() == 2);
  CHECK(without_auth(script->sent_[0].headers_).empty());
  const std::vector<Header> next{{"cont-yn", "Y"}, {"next-key", "K1"}};
  CHECK(without_auth(script->sent_[1].headers_) == next);
  CHECK(script->sent_[1].target_ == "/v1/orders?account=ACC&state=open");
  const auto absent = client->working_orders();
  REQUIRE(absent);
  CHECK(absent.value().orders_.size() == 1);
  const std::vector<std::vector<Header>> unfinished{{{"cont-yn", "X"}, {"next-key", "K1"}}, {{"cont-yn", "Y"}}};
  for (const auto& headers : unfinished) {
    script->add(200, page({row("1", "AAPL")}), headers);
    CHECK(incomplete(client->working_orders()));
  }
  script->add(200, page({}), {{"cont-yn", "Y"}, {"next-key", "K1"}});
  CHECK(incomplete(client->working_orders()));
  script->add(200, R"({"result":"0","data":{}})");
  CHECK(incomplete(client->working_orders()));
  const std::string minute = R"({"day":"20260302","hm":"0930","o":"1","h":"2","l":"1","c":"2","v":"5"})";
  script->add(200, page({minute}), {{"cont-yn", "Y"}});
  script->add(200, page({minute}), {{"cont-yn", "N"}});
  const auto resumable = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1));
  REQUIRE(resumable);
  CHECK(resumable.value().next_cursor_ == std::optional<std::string>("2026-03-02T14:30:00Z"));
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1)).value().next_cursor_);

  auto other = std::make_shared<Script>();
  other->add(200, page({row("1", "AAPL")}), {{"cont-yn", "X"}});
  const auto other_flag = variant_client(other)->working_orders();
  REQUIRE(other_flag);
  CHECK(other_flag.value().orders_.size() == 1);
}

TEST_CASE("a cursor pages on in place of the request field as text and ends on a flag a cap or a repeat", "[pages]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  const auto more = [](const char* next) {
    return std::string(R"("more":"Y","next":")") + next + R"(",)";
  };
  script->add(200, page({row("1", "AAPL")}, more("c1")));
  script->add(200, page({}, R"("more":"N",)"));
  REQUIRE(client->order_history(day, day));
  CHECK(script->sent_[0].target_ == "/v1/orders/history?account=ACC&cursor=&from=20260302&to=20260302");
  CHECK(script->sent_[1].target_ == "/v1/orders/history?account=ACC&cursor=c1&from=20260302&to=20260302");
  for (const char* next : {"c1", "c2", "c3"}) {
    script->add(200, page({row("1", "AAPL")}, more(next)));
  }
  CHECK(incomplete(client->order_history(day, day)));
  CHECK(script->sent_.size() == 5);
  script->add(200, page({row("1", "AAPL")}, more("c1")));
  script->add(200, page({row("2", "AAPL")}, more("c1")));
  CHECK(incomplete(client->order_history(day, day)));
  script->add(200, page({}));
  CHECK(incomplete(client->order_history(day, day)));
  for (const char* flag : {R"("more":{},)", R"("more":["N"],)"}) {
    script->add(200, page({}, flag));
    const auto listed = client->order_history(day, day);
    REQUIRE(incomplete(listed));
    CHECK(listed.error().message_.find("not a text") != std::string::npos);
  }
  script->add(200, page({row("1", "AAPL")}, R"("more":"Y","next":5,)"));
  const auto number = client->order_history(day, day);
  REQUIRE(!number);
  CHECK(number.error().message_.find("cursor is not a text") != std::string::npos);
  script->add(200, page({}, R"("more":"N","next":5,)"));
  CHECK(client->order_history(day, day));
}

TEST_CASE("pages count up past a page flag to a short page", "[pages]") {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  const auto listed_row = [](int id) {
    return R"({"id":")" + std::to_string(id) +
      R"(","code":"AAPL","lbl":"BUY","ord":"00","tif":"G","qty":"5","st":"done"})";
  };
  std::string full;
  for (int id = 1; id <= 6; ++id) {
    full += (full.empty() ? "" : ",") + listed_row(id);
  }
  script->add(200, R"({"more":"Y","rows":[)" + full + "]}");
  script->add(200, R"({"rows":[)" + listed_row(7) + "]}");
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  CHECK(history.value().orders_.size() == 7);
  REQUIRE(script->sent_.size() == 2);
  CHECK(script->sent_[1].target_.find("page=2") != std::string::npos);
}

TEST_CASE(
  "bars go back from the oldest row only when asked keep the newest and fail a row at the bound sent", "[pages]"
) {
  auto script = std::make_shared<Script>();
  auto client = strict_client(script);
  const auto at = epoch_ms(script->now_);
  const auto rows = [&](std::initializer_list<int> minutes) {
    std::string out = R"({"rows":[)";
    for (const int minute : minutes) {
      out += (out.back() == '[' ? "" : ",") + std::string(R"({"t":)") + std::to_string(at - minute * 60000) +
        R"(,"s":"AAPL","o":"1","h":"2","l":"1","c":"2","v":"5","cur":"USD"})";
    }
    return out + "]}";
  };
  script->add(200, rows({13, 12, 11}));
  const auto one = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2));
  REQUIRE(one);
  REQUIRE(one.value().bars_.size() == 2);
  CHECK(one.value().bars_[0].timestamp_ == script->now_ - std::chrono::minutes(12));
  CHECK(script->sent_.size() == 1);
  script->add(200, rows({13, 12, 11}));
  script->add(200, rows({15, 14}));
  auto query = bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 4);
  query.page_through_ = true;
  const auto paged = client->bars(query);
  REQUIRE(paged);
  REQUIRE(paged.value().bars_.size() == 4);
  CHECK(paged.value().bars_[0].timestamp_ == script->now_ - std::chrono::minutes(14));
  REQUIRE(script->sent_.size() == 3);
  CHECK(script->sent_[2].target_.find("to=2026-03-02T15%3A46%3A58Z") != std::string::npos);
  CHECK(outcome(client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 6))) == SendOutcome::REFUSED_LOCALLY);
  CHECK(script->sent_.size() == 3);
  auto bounded = bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1);
  bounded.before_ = script->now_ - std::chrono::milliseconds(118500);
  script->add(200, rows({2, 3}));
  CHECK(!client->bars(bounded));
  script->add(
    200,
    R"({"rows":[{"t":)" + std::to_string(at - 1000) +
      R"(,"s":"AAPL","o":"1","h":"2","l":"1","c":"2","v":"5","cur":"USD"}]})"
  );
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1)));
}

TEST_CASE("bars always page back past repeats and stop at the day asked and a short page ends a listing", "[pages]") {
  auto script = std::make_shared<Script>();
  script->add(
    200,
    R"({"rows":[{"t":1772427660000,"o":"1","h":"2","l":"1","c":"2","v":"5"},)"
    R"({"t":1772427600000,"o":"1","h":"2","l":"1","c":"2","v":"5"}]})"
  );
  script->add(200, R"({"rows":[{"id":"1","code":"AAPL","lbl":"BUY","qty":"1","at":"1772409600000"}]})");
  auto client = connect<ahead::Operations>(script, keyed<ahead::Config>());
  const auto series = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 5));
  REQUIRE(series);
  CHECK(series.value().bars_.size() == 2);
  REQUIRE(client->order_history(day, day));
  CHECK(script->sent_.size() == 2);
  const auto at = epoch_ms(script->now_);
  const auto bar = [&](int minute) {
    return R"({"t":)" + std::to_string(at - minute * 60000) + R"(,"o":"1","h":"2","l":"1","c":"2","v":"5"})";
  };
  script->add(200, R"({"rows":[)" + bar(2) + "]}");
  script->add(200, R"({"rows":[)" + bar(2) + "," + bar(3) + "," + bar(3) + "]}");
  script->add(200, R"({"rows":[)" + bar(4) + "]}");
  const auto walked = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 3));
  REQUIRE(walked);
  CHECK(walked.value().bars_.size() == 3);
  CHECK(!walked.value().next_cursor_);
  script->add(200, R"({"rows":[)" + bar(2) + "]}");
  auto unreadable = bar(2);
  script->add(200, R"({"rows":[)" + unreadable.replace(unreadable.find(R"("c":"2")"), 7, R"("c":"x")") + "]}");
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2)));
  script->add(200, R"({"rows":[)" + bar(0) + "," + bar(2) + "]}");
  script->add(200, R"({"rows":[)" + bar(0) + "," + bar(2) + "]}");
  const auto short_series = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 3));
  REQUIRE(short_series);
  CHECK(short_series.value().bars_.size() == 1);
  CHECK(short_series.value().next_cursor_ == std::optional<std::string>("2026-03-02T15:58:00Z"));
}

TEST_CASE("a partial series ends at a repeated cursor and returns it and fails a bar after its bound", "[pages]") {
  auto script = std::make_shared<Script>();
  auto client = signed_client<jwt::Operations, jwt::Config>(script, "S3CRET");
  const auto at = epoch_ms(script->now_);
  const auto bar = [&](int minute) {
    return R"({"t":)" + std::to_string(at - minute * 60000) + R"(,"o":"1","h":"2","l":"1","c":"2","v":"5"})";
  };
  script->add(200, R"({"next":"c1","rows":[)" + bar(11) + "," + bar(12) + "]}");
  script->add(200, R"({"next":"c1","rows":[)" + bar(13) + "," + bar(14) + "]}");
  script->add(200, R"({"next":"c9","rows":[)" + bar(11) + "," + bar(12) + "]}");
  const auto series = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 9));
  REQUIRE(series);
  CHECK(series.value().bars_.size() == 4);
  CHECK(series.value().next_cursor_ == std::optional<std::string>("c1"));
  CHECK(script->sent_.size() == 2);
  const auto met = client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 2));
  REQUIRE(met);
  CHECK(met.value().next_cursor_ == std::optional<std::string>("c9"));
  script->add(200, R"({"next":"c1","rows":[)" + bar(0) + "]}");
  CHECK(!client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1)));
  script->add(200, R"({"rows":[{"t":)" + std::to_string(at - 1000) + R"(,"o":"1","h":"2","l":"1","c":"2","v":"5"}]})");
  CHECK(client->bars(bars_of(atl::BarInterval{1, atl::BarUnit::MINUTE}, 1)));
}

// The words the library's types hold, on a KR market.

TEST_CASE("a quote reads its top of book and an instrument its own fields and grid", "[words]") {
  auto script = std::make_shared<Script>();
  auto client = connect<words::Operations>(script, keyed<words::Config>());
  const atl::InstrumentId samsung{atl::Country::KR, atl::Venue::COMBINED, "005930"};
  script->add(200, R"({"last":"70000","bid":"69900","ask":"70000","bq":"3","aq":"4"})");
  script->add(200, R"({"last":"70000"})");
  const auto quote = client->quote(samsung);
  REQUIRE(quote);
  REQUIRE(quote.value().top_of_book_);
  CHECK(quote.value().top_of_book_->bid_price_ == atl::Decimal64::parse("69900"));
  CHECK(quote.value().top_of_book_->ask_quantity_ == atl::Decimal64::parse("4"));
  CHECK(!client->quote(samsung).value().top_of_book_);

  script->add(200, R"({"name":"S","en":"Samsung","isin":"KR7005930003","mkt":"STK","kind":"EF","st":"L"})");
  script->add(200, R"({"name":"S","mkt":"KNX"})");
  const auto etf = client->instrument(samsung);
  REQUIRE(etf);
  CHECK(etf.value().english_name_ == "Samsung");
  CHECK(etf.value().isin_ == "KR7005930003");
  CHECK(etf.value().segment_.str() == "KOSPI");
  CHECK(etf.value().type_ == atl::SecurityType::ETF);
  CHECK(etf.value().status_ == atl::InstrumentStatus::ACTIVE);
  CHECK(etf.value().price_rule_.on_tick(atl::Decimal64::parse("70005")) == std::optional<bool>(true));
  const auto other = client->instrument(samsung);
  REQUIRE(other);
  CHECK(other.value().segment_.str() == "KNX");
  CHECK(other.value().type_ == atl::SecurityType::UNKNOWN);
}

TEST_CASE("holdings read totals of the last page and each row's own country and purchase value", "[words]") {
  auto script = std::make_shared<Script>();
  auto client = connect<words::Operations>(script, keyed<words::Config>());
  script->add(
    200,
    R"({"sum":{"p":"1","m":"1","l":"0"},"usd":{"p":null,"m":null,"l":null},"rows":[)"
    R"({"asset":"005930","qty":"10","avg":"100","rt":"-12.5","ctry":"KR"},)"
    R"({"asset":"AAPL","qty":"1","avg":"200","rt":"3","ctry":"US","cur":"USD"}]})"
  );
  script->add(
    200, R"({"sum":{"p":"1000","m":"1100","l":"100"},"rows":[{"asset":"TSLA","qty":"2","avg":"5","cur":"USD"}]})"
  );
  script->add(200, R"({"sum":{"p":"1"},"rows":[]})");
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().totals_.size() == 1);
  CHECK(held.value().totals_[0].market_value_ == atl::Decimal64::parse("1100"));
  const auto& positions = held.value().positions_;
  REQUIRE(positions.size() == 3);
  CHECK(positions[0].purchase_value_.amount_ == atl::Decimal64::parse("1000"));
  CHECK(positions[0].unrealized_return_ == atl::Decimal64::parse("-0.125"));
  CHECK(positions[0].instrument_.venue_ == atl::Venue::COMBINED);
  CHECK(positions[1].instrument_.country_ == atl::Country::US);
  CHECK(positions[1].instrument_.venue_ == atl::Venue::UNSPECIFIED);
  CHECK(positions[1].purchase_value_.currency_ == atl::Currency::usd());
  CHECK(positions[2].instrument_.country_ == atl::Country::US);
  CHECK(script->sent_[1].target_.find("page=2") != std::string::npos);
  CHECK(!client->holdings());
}

TEST_CASE("a listed order reads its session venue fills and times and an average from its amount", "[words]") {
  auto script = std::make_shared<Script>();
  auto client = connect<words::Operations>(script, keyed<words::Config>());
  script->add(
    200,
    R"({"rows":[{"id":"1","code":"005930","side":"B","ord":"07","st":"L","qty":"10","trig":"5","cx":"1772409700000",)"
    R"("fx":"1772409650000","fee":"1.5","tax":"2","amt":"700","done":"10"},)"
    R"({"id":"2","code":"AAPL","side":"S","ord":"00","qty":"1","amt":"0","done":"0","cur":"USD"},)"
    R"({"id":"3","code":"005930","side":"S","ord":"99","qty":"1"}]})"
  );
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  const auto& orders = history.value().orders_;
  REQUIRE(orders.size() == 3);
  const auto& late = orders[0];
  CHECK(late.session_ == atl::OrderSession::AFTER_HOURS_AUCTION);
  CHECK(late.type_ == atl::OrderType::LIMIT);
  CHECK(late.status_ == atl::OrderStatus::FILLED);
  CHECK(late.venue_ == atl::Venue::KRX);
  CHECK(late.trigger_price_ == atl::Decimal64::parse("5"));
  CHECK(late.canceled_at_ == std::chrono::system_clock::time_point(std::chrono::milliseconds(1772409700000)));
  CHECK(late.execution_.filled_at_ == std::chrono::system_clock::time_point(std::chrono::milliseconds(1772409650000)));
  CHECK(late.execution_.commission_->amount_ == atl::Decimal64::parse("1.5"));
  CHECK(late.execution_.tax_->currency_ == atl::Currency::krw());
  CHECK(late.execution_.average_filled_price_ == atl::Decimal64::parse("70"));
  CHECK(orders[1].session_ == atl::OrderSession::REGULAR);
  CHECK(!orders[1].execution_.filled_amount_);
  CHECK(orders[1].instrument_.country_ == atl::Country::US);
  CHECK(orders[1].currency_ == atl::Currency::usd());
  CHECK(orders[2].session_ == atl::OrderSession::UNKNOWN);
}

// The calendar: rows, covered days, named days and always open.

static_assert(Caps<sample::Operations>::has_calendar_range && !Caps<sample::Operations>::has_calendar_sessions);
static_assert(Caps<forms::Operations>::has_calendar_range && Caps<forms::Operations>::has_calendar_sessions);
static_assert(!Caps<words::Operations>::has_calendar_range && !Caps<words::Operations>::has_calendar_sessions);
static_assert(Caps<strict::Operations>::has_calendar_range && Caps<strict::Operations>::has_calendar_sessions);
static_assert(Caps<words::Operations>::has_calendar && !Caps<sideless::Operations>::has_calendar);

TEST_CASE("calendar rows open or close by a field over pages and the last answer serves a day it lists", "[calendar]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  const auto row = [](std::string date, std::string open) {
    return R"({"bas_dt":")" + date + R"(","open_yn":")" + open + R"("})";
  };
  script->add(200, R"({"result":"0","data":{"days":[{"bas_dt":"x"},7]}})", {{"tr-cont", "M"}, {"day-key", "K2"}});
  script->add(
    200,
    R"({"result":"0","data":{"days":[)" + row("20260304", "N") + "," + row("20260302", "Y") +
      R"(,{"bas_dt":"2026-03-04"}]}})"
  );
  const auto read = client->calendar();
  REQUIRE(read);
  CHECK(script->sent_[0].target_ == "/v1/holidays?base=20260302");
  CHECK(without_auth(script->sent_[1].headers_) == std::vector<Header>{{"tr-cont", "N"}, {"day-key", "K2"}});
  const auto& days = read.value().days_;
  REQUIRE(days.size() == 2);
  CHECK((days[0].date_ == day && days[0].open_ && !days[0].regular_));
  CHECK((days[1].date_ == atl::Date{2026, 3, 4} && !days[1].open_));
  CHECK(read.value().unreadable_days_ == 3);
  REQUIRE(client->calendar(atl::Date{2026, 3, 4}));
  CHECK(script->sent_.size() == 2);
  script->add(200, R"({"result":"0","data":{"days":[)" + row("20260303", "X") + "]}}");
  CHECK(!client->calendar(atl::Date{2026, 3, 3}));
  CHECK(client->calendar(day));
  CHECK(script->sent_.size() == 3);
}

TEST_CASE("covered dates no row lists are closed unless a row was lost and hours stand only in order", "[calendar]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200,
    R"({"days":[{"date":"2026-03-02","open":"09:30","close":"16:00","early":"04:00","late":"20:00"},)"
    R"({"date":"2026-03-04","open":"16:00","close":"09:30"},)"
    R"({"date":"2026-03-05","open":"09:30","close":"13:00","early":"10:00","late":"20:00"}]})"
  );
  const auto read = client->calendar(day);
  REQUIRE(read);
  CHECK(script->sent_[0].target_ == "/v1/calendar?start=2026-03-02&end=2026-03-06");
  const auto& days = read.value().days_;
  REQUIRE(days.size() == 5);
  CHECK(
    (days[0].regular_ && days[0].regular_->opens_at_ == utc(0, 14, 30) && days[0].regular_->closes_at_ == utc(0, 21))
  );
  CHECK((days[0].extended_ && days[0].extended_->opens_at_ == utc(0, 9) && days[0].extended_->closes_at_ == utc(1, 1)));
  CHECK((!days[1].open_ && days[2].open_ && !days[2].regular_ && days[3].regular_ && !days[3].extended_));
  CHECK(!days[4].open_);
  script->add(200, R"({"days":[{"date":"bad"},{"date":"2026-03-02"}]})");
  const auto lost = client->calendar();
  REQUIRE(lost);
  CHECK(script->sent_[1].target_ == "/v1/calendar?start=2026-03-01&end=2026-03-05");
  CHECK((lost.value().days_.size() == 1 && lost.value().unreadable_days_ == 1));
  script->add(200, R"({"days":[{"date":"2026-03-09"}]})");
  CHECK(!client->calendar(day));
}

TEST_CASE("named days are open or read by their status and a malformed parent fails", "[calendar]") {
  auto script = std::make_shared<Script>();
  auto client = connect<words::Operations>(script, keyed<words::Config>());
  const atl::Date next{2026, 3, 3};
  script->add(
    200,
    R"({"data":{"before":{"date":"2026-03-02","session":null},"day":{"date":"2026-03-03","session":null},"after":7}})"
  );
  const auto read = client->calendar(next, atl::Country::KR);
  REQUIRE(read);
  CHECK(script->sent_[0].target_ == "/v1/market-days?date=2026-03-03");
  const auto& days = read.value().days_;
  REQUIRE(days.size() == 2);
  CHECK((days[0].date_ == day && days[0].open_ && days[1].date_ == next && !days[1].open_));
  script->add(200, R"({"data":{"day":{"date":"2026-03-03"}}})");
  CHECK(!client->calendar(next, atl::Country::KR));
  script->add(200, R"({"data":[]})");
  CHECK(!client->calendar(next, atl::Country::KR));
}

TEST_CASE("an always open calendar answers its days whole with no request", "[calendar]") {
  auto script = std::make_shared<Script>();
  const auto read = strict_client(script)->calendar();
  REQUIRE(read);
  const auto& days = read.value().days_;
  REQUIRE(days.size() == 3);
  CHECK((days[0].date_ == atl::Date{2026, 3, 1} && days[2].date_ == atl::Date{2026, 3, 3}));
  CHECK((days[0].regular_->opens_at_ == utc(-1, 5) && days[0].regular_->closes_at_ == utc(0, 5)));
  CHECK(script->sent_.empty());
}
