// C ABI shim between Rust and the Widevine CDM (Chromium CDM interface 10).
// The CDM API is a C++ vtable interface; this file implements Host_10,
// Buffer, DecryptedBlock and FileIO, and forwards callbacks to Rust.
// Decrypted output is copied into a caller-provided buffer only.
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

#include "content_decryption_module.h"

extern "C" {
struct nf_host_cb {
  void* ctx;
  void (*on_initialized)(void* ctx, bool ok);
  void (*on_new_session)(void* ctx, uint32_t pid, const char* sid, uint32_t sn);
  void (*on_resolve)(void* ctx, uint32_t pid);
  void (*on_reject)(void* ctx, uint32_t pid, uint32_t exc, uint32_t sys,
                    const char* msg, uint32_t mn);
  void (*on_message)(void* ctx, const char* sid, uint32_t sn, uint32_t type,
                     const char* msg, uint32_t mn);
  void (*on_key)(void* ctx, const uint8_t* kid, uint32_t kn, uint32_t status);
  void (*set_timer)(void* ctx, int64_t delay_ms, void* timer_ctx);
  // License expiry (cdm::Time, Unix seconds; 0 = none). No key data.
  void (*on_expiry)(void* ctx, double expiry);
};

struct nf_input {
  const uint8_t* data;
  uint32_t data_size;
  uint32_t scheme;  // 0 clear, 1 cenc, 2 cbcs
  const uint8_t* key_id;
  uint32_t key_id_size;
  const uint8_t* iv;
  uint32_t iv_size;
  const uint32_t* subsamples;  // pairs: clear, cipher
  uint32_t num_subsamples;
  uint32_t crypt_byte_block;
  uint32_t skip_byte_block;
  int64_t timestamp;
};
}

namespace {

class VecBuffer : public cdm::Buffer {
 public:
  explicit VecBuffer(uint32_t cap) : v_(cap), size_(0) {}
  void Destroy() override { delete this; }
  uint32_t Capacity() const override { return (uint32_t)v_.size(); }
  uint8_t* Data() override { return v_.data(); }
  void SetSize(uint32_t s) override { size_ = s; }
  uint32_t Size() const override { return size_; }

 private:
  std::vector<uint8_t> v_;
  uint32_t size_;
};

class Block : public cdm::DecryptedBlock {
 public:
  ~Block() override {
    if (buf_) buf_->Destroy();
  }
  void SetDecryptedBuffer(cdm::Buffer* b) override { buf_ = b; }
  cdm::Buffer* DecryptedBuffer() override { return buf_; }
  void SetTimestamp(int64_t t) override { ts_ = t; }
  int64_t Timestamp() const override { return ts_; }

 private:
  cdm::Buffer* buf_ = nullptr;
  int64_t ts_ = 0;
};

// CDM-private state (device certificate) stored as plain files in one dir.
class DirFileIO : public cdm::FileIO {
 public:
  DirFileIO(cdm::FileIOClient* c, std::string dir) : c_(c), dir_(std::move(dir)) {}
  void Open(const char* name, uint32_t n) override {
    path_ = dir_ + "/" + std::string(name, n);
    c_->OnOpenComplete(cdm::FileIOClient::Status::kSuccess);
  }
  void Read() override {
    std::vector<uint8_t> d;
    if (FILE* f = fopen(path_.c_str(), "rb")) {
      uint8_t tmp[4096];
      size_t r;
      while ((r = fread(tmp, 1, sizeof tmp, f)) > 0) d.insert(d.end(), tmp, tmp + r);
      fclose(f);
    }
    c_->OnReadComplete(cdm::FileIOClient::Status::kSuccess, d.data(), (uint32_t)d.size());
  }
  void Write(const uint8_t* data, uint32_t n) override {
    bool ok = false;
    if (FILE* f = fopen(path_.c_str(), "wb")) {
      ok = fwrite(data, 1, n, f) == n;
      fclose(f);
    }
    c_->OnWriteComplete(ok ? cdm::FileIOClient::Status::kSuccess
                           : cdm::FileIOClient::Status::kError);
  }
  void Close() override { delete this; }

 private:
  cdm::FileIOClient* c_;
  std::string dir_, path_;
};

class Host : public cdm::Host_10 {
 public:
  Host(nf_host_cb cb, std::string dir) : cb_(cb), dir_(std::move(dir)) {}
  cdm::ContentDecryptionModule_10* cdm = nullptr;

  cdm::Buffer* Allocate(uint32_t cap) override { return new VecBuffer(cap); }
  void SetTimer(int64_t ms, void* c) override { cb_.set_timer(cb_.ctx, ms, c); }
  cdm::Time GetCurrentWallTime() override {
    // Microseconds, as gettimeofday gave (std::chrono also builds with MSVC).
    int64_t us = std::chrono::duration_cast<std::chrono::microseconds>(
                     std::chrono::system_clock::now().time_since_epoch())
                     .count();
    return us / 1000000 + (us % 1000000) / 1e6;
  }
  void OnInitialized(bool ok) override { cb_.on_initialized(cb_.ctx, ok); }
  void OnResolveKeyStatusPromise(uint32_t pid, cdm::KeyStatus) override {
    cb_.on_resolve(cb_.ctx, pid);
  }
  void OnResolveNewSessionPromise(uint32_t pid, const char* s, uint32_t n) override {
    cb_.on_new_session(cb_.ctx, pid, s, n);
  }
  void OnResolvePromise(uint32_t pid) override { cb_.on_resolve(cb_.ctx, pid); }
  void OnRejectPromise(uint32_t pid, cdm::Exception e, uint32_t sys, const char* m,
                       uint32_t mn) override {
    cb_.on_reject(cb_.ctx, pid, (uint32_t)e, sys, m, mn);
  }
  void OnSessionMessage(const char* s, uint32_t sn, cdm::MessageType t, const char* m,
                        uint32_t mn) override {
    cb_.on_message(cb_.ctx, s, sn, (uint32_t)t, m, mn);
  }
  void OnSessionKeysChange(const char*, uint32_t, bool, const cdm::KeyInformation* k,
                           uint32_t n) override {
    for (uint32_t i = 0; i < n; i++)
      cb_.on_key(cb_.ctx, k[i].key_id, k[i].key_id_size, (uint32_t)k[i].status);
  }
  void OnExpirationChange(const char*, uint32_t, cdm::Time t) override {
    cb_.on_expiry(cb_.ctx, t);
  }
  void OnSessionClosed(const char*, uint32_t) override {}
  void SendPlatformChallenge(const char*, uint32_t, const char*, uint32_t) override {
    cdm::PlatformChallengeResponse r{};
    cdm->OnPlatformChallengeResponse(r);
  }
  void EnableOutputProtection(uint32_t) override {}
  void QueryOutputProtectionStatus() override {
    cdm->OnQueryOutputProtectionStatus(cdm::kQuerySucceeded, cdm::kLinkTypeInternal,
                                       cdm::kProtectionHDCP);
  }
  void OnDeferredInitializationDone(cdm::StreamType, cdm::Status) override {}
  cdm::FileIO* CreateFileIO(cdm::FileIOClient* c) override { return new DirFileIO(c, dir_); }
  void RequestStorageId(uint32_t v) override { cdm->OnStorageId(v, nullptr, 0); }

 private:
  nf_host_cb cb_;
  std::string dir_;
};

void* get_host(int version, void* user) {
  return version == cdm::Host_10::kVersion ? static_cast<cdm::Host_10*>((Host*)user)
                                           : nullptr;
}

}  // namespace

typedef void* (*create_fn)(int, const char*, uint32_t, GetCdmHostFunc, void*);

extern "C" {

void* nf_cdm_create(void* create, nf_host_cb cb, const char* storage_dir) {
  auto* h = new Host(cb, storage_dir);
  const char ks[] = "com.widevine.alpha";
  h->cdm = (cdm::ContentDecryptionModule_10*)((create_fn)create)(
      cdm::ContentDecryptionModule_10::kVersion, ks, sizeof ks - 1, get_host, h);
  if (!h->cdm) {
    delete h;
    return nullptr;
  }
  return h;
}

void nf_cdm_initialize(void* h, bool distinctive_id, bool persistent) {
  ((Host*)h)->cdm->Initialize(distinctive_id, persistent, false);
}

void nf_cdm_set_server_cert(void* h, uint32_t pid, const uint8_t* d, uint32_t n) {
  ((Host*)h)->cdm->SetServerCertificate(pid, d, n);
}

void nf_cdm_create_session(void* h, uint32_t pid, const uint8_t* init, uint32_t n) {
  ((Host*)h)->cdm->CreateSessionAndGenerateRequest(pid, cdm::kTemporary, cdm::kCenc, init, n);
}

void nf_cdm_update_session(void* h, uint32_t pid, const char* sid, uint32_t sn,
                           const uint8_t* resp, uint32_t rn) {
  ((Host*)h)->cdm->UpdateSession(pid, sid, sn, resp, rn);
}

void nf_cdm_close_session(void* h, uint32_t pid, const char* sid, uint32_t sn) {
  ((Host*)h)->cdm->CloseSession(pid, sid, sn);
}

void nf_cdm_timer_expired(void* h, void* ctx) { ((Host*)h)->cdm->TimerExpired(ctx); }

static void to_input(const nf_input* in, std::vector<cdm::SubsampleEntry>& subs,
                     cdm::InputBuffer_2& b) {
  subs.resize(in->num_subsamples);
  for (uint32_t i = 0; i < in->num_subsamples; i++)
    subs[i] = {in->subsamples[2 * i], in->subsamples[2 * i + 1]};
  b = {};
  b.data = in->data;
  b.data_size = in->data_size;
  b.encryption_scheme = (cdm::EncryptionScheme)in->scheme;
  b.key_id = in->key_id;
  b.key_id_size = in->key_id_size;
  b.iv = in->iv;
  b.iv_size = in->iv_size;
  b.subsamples = subs.empty() ? nullptr : subs.data();
  b.num_subsamples = in->num_subsamples;
  b.pattern = {in->crypt_byte_block, in->skip_byte_block};
  b.timestamp = in->timestamp;
}

class Frame : public cdm::VideoFrame {
 public:
  ~Frame() override {
    if (buf_) buf_->Destroy();
  }
  void SetFormat(cdm::VideoFormat f) override { fmt_ = f; }
  cdm::VideoFormat Format() const override { return fmt_; }
  void SetSize(cdm::Size s) override { size_ = s; }
  cdm::Size Size() const override { return size_; }
  void SetFrameBuffer(cdm::Buffer* b) override { buf_ = b; }
  cdm::Buffer* FrameBuffer() override { return buf_; }
  void SetPlaneOffset(cdm::VideoPlane p, uint32_t o) override { off_[p] = o; }
  uint32_t PlaneOffset(cdm::VideoPlane p) override { return off_[p]; }
  void SetStride(cdm::VideoPlane p, uint32_t s) override { stride_[p] = s; }
  uint32_t Stride(cdm::VideoPlane p) override { return stride_[p]; }
  void SetTimestamp(int64_t t) override { ts_ = t; }
  int64_t Timestamp() const override { return ts_; }

  cdm::VideoFormat fmt_ = cdm::kUnknownVideoFormat;
  cdm::Size size_{0, 0};
  cdm::Buffer* buf_ = nullptr;
  uint32_t off_[3] = {0, 0, 0}, stride_[3] = {0, 0, 0};
  int64_t ts_ = 0;
};

uint32_t nf_cdm_init_video(void* h, uint32_t codec, uint32_t profile, int32_t w, int32_t hh,
                           const uint8_t* extra, uint32_t extra_n, uint32_t scheme) {
  cdm::VideoDecoderConfig_2 c{};
  c.codec = (cdm::VideoCodec)codec;
  c.profile = (cdm::VideoCodecProfile)profile;
  c.format = cdm::kI420;
  c.coded_size = {w, hh};
  c.extra_data = const_cast<uint8_t*>(extra);
  c.extra_data_size = extra_n;
  c.encryption_scheme = (cdm::EncryptionScheme)scheme;
  return ((Host*)h)->cdm->InitializeVideoDecoder(c);
}

void nf_cdm_deinit_video(void* h) {
  ((Host*)h)->cdm->DeinitializeDecoder(cdm::kStreamTypeVideo);
}

// Drop the decoder's queued input and output (seek, decode error). stream: 0 audio, 1 video.
void nf_cdm_reset_decoder(void* h, uint32_t stream) {
  ((Host*)h)->cdm->ResetDecoder((cdm::StreamType)stream);
}

typedef void (*nf_frame_cb)(void* ctx, int64_t ts, uint32_t fmt, int32_t w, int32_t hh,
                            const uint8_t* base, const uint32_t* offs, const uint32_t* strides);

// Decrypt + decode one sample inside the CDM (data == null flushes).
// On kSuccess the decoded picture is passed to cb; returns cdm::Status.
uint32_t nf_cdm_decode(void* h, const nf_input* in, nf_frame_cb cb, void* ctx) {
  std::vector<cdm::SubsampleEntry> subs;
  cdm::InputBuffer_2 b;
  to_input(in, subs, b);
  Frame f;
  cdm::Status st = ((Host*)h)->cdm->DecryptAndDecodeFrame(b, &f);
  if (st == cdm::kSuccess && f.buf_)
    cb(ctx, f.ts_, f.fmt_, f.size_.width, f.size_.height, f.buf_->Data(), f.off_, f.stride_);
  return st;
}

// Returns cdm::Status; on success copies plaintext (same size as input) into out.
uint32_t nf_cdm_decrypt(void* h, const nf_input* in, uint8_t* out, uint32_t out_cap,
                        uint32_t* out_size) {
  std::vector<cdm::SubsampleEntry> subs(in->num_subsamples);
  for (uint32_t i = 0; i < in->num_subsamples; i++)
    subs[i] = {in->subsamples[2 * i], in->subsamples[2 * i + 1]};
  cdm::InputBuffer_2 b{};
  b.data = in->data;
  b.data_size = in->data_size;
  b.encryption_scheme = (cdm::EncryptionScheme)in->scheme;
  b.key_id = in->key_id;
  b.key_id_size = in->key_id_size;
  b.iv = in->iv;
  b.iv_size = in->iv_size;
  b.subsamples = subs.empty() ? nullptr : subs.data();
  b.num_subsamples = in->num_subsamples;
  b.pattern = {in->crypt_byte_block, in->skip_byte_block};
  b.timestamp = in->timestamp;
  Block blk;
  cdm::Status st = ((Host*)h)->cdm->Decrypt(b, &blk);
  if (st != cdm::kSuccess) return st;
  cdm::Buffer* buf = blk.DecryptedBuffer();
  if (!buf || buf->Size() > out_cap) return cdm::kDecryptError;
  memcpy(out, buf->Data(), buf->Size());
  *out_size = buf->Size();
  return cdm::kSuccess;
}

void nf_cdm_destroy(void* h) {
  auto* host = (Host*)h;
  host->cdm->Destroy();
  delete host;
}
}
