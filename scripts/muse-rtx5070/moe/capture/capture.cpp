// Capture dense Muse FFN inputs and post-SwiGLU block energies for router fitting.
#include "llama-cpp.h"
#include "ggml-backend.h"
#include <array>
#include <charconv>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
namespace fs = std::filesystem;
constexpr int layers = 52, width = 6656, groups = 78, block = 256, seq = 512, batch_size = 128;
static_assert(sizeof(float)==4 && seq % batch_size == 0);
static void check(bool ok, const std::string & msg) { if(!ok) throw std::runtime_error(msg); }
struct Capture {
    bool post = false;
    int file_count() const {return post ? layers : 2*layers;}
    std::array<std::ofstream, layers*2> writers;
    std::array<int, layers*2> counts{};
    struct Stats { int k=0, tokens=0; std::array<int,13> hits{}; };
    std::array<Stats,layers> routes{};
    std::ofstream csv;
    void record(int layer, const ggml_tensor *t) {
        check(t->type==GGML_TYPE_I32 && t->ne[0]>=1 && t->ne[0]<=13 && t->ne[1]==batch_size &&
              t->ne[2]==1 && t->ne[3]==1 && ggml_is_contiguous(t), "Bad pilot_route shape");
        auto & s=routes[layer];
        int k=int(t->ne[0]);
        check(!s.k || s.k==k, "Changed k in batch");
        s.k=k;
        std::array<int32_t,batch_size*13> ids;
        ggml_backend_tensor_get(t,ids.data(),0,batch_size*k*sizeof(int32_t));
        for(int row=0;row<batch_size;row++){
            unsigned mask=0;
            for(int j=0;j<k;j++) {
                int id=ids[row*k+j];
                if(id<0 || id>=13 || mask & (1u<<id)) throw std::runtime_error("Invalid or duplicate expert ID");
                mask|=1u<<id;
                ++s.hits[id];
            }
            ++s.tokens;
        }
    }
    void report(const char *phase,int tokens){
        if(!csv.is_open()){
            csv.exceptions(std::ios::badbit|std::ios::failbit);
            csv.open("routes.csv");
            csv<<"split,layer,k,tokens";
            for(int id=0;id<13;++id) csv<<",expert_"<<id;
            csv<<"\n";
        }
        for(int il=0;il<layers;++il){
            const auto & s=routes[il];
            check(!s.k || s.tokens==tokens,"Incomplete routing stats for "+std::to_string(il));
            csv<<phase<<','<<il<<','<<s.k<<','<<s.tokens;
            int total=0;
            for(int v:s.hits){csv<<','<<v; total+=v;}
            check(total==s.k*s.tokens,"Inconsistent route counts");
            csv<<'\n';
        }
        csv.flush();
        routes={};
    }
    std::vector<float> raw, reduced;
    std::string error;
    void open(const fs::path & dir) {
        check(fs::create_directory(dir), "Destination already exists: "+dir.string());
        counts.fill(0);
        for(int i=0;i<file_count();++i) {
            auto & s=writers[i];
            s.exceptions(std::ios::badbit|std::ios::failbit);
            s.open(dir/((post ? "z-" : i<layers?"x-":"y-")+std::to_string(i%layers)+".bin"),std::ios::binary);
        }
    }
    void finish(int tokens) {
        for (int i=0;i<file_count();++i) {
            int stride = i<layers?width:groups;
            auto & s=writers[i];
            check(counts[i]==tokens && s.tellp()==std::streamoff(tokens*stride*sizeof(float)), "Unexpected output size "+std::to_string(i));
            s.close();
        }
    }
    static int index(std::string_view name, bool only_post=false) {
        int offset;
        if(only_post){
            if(name.starts_with("ffn_post_norm-")) {offset=0; name.remove_prefix(14);}
            else if(name.starts_with("pilot_route-")) {offset=layers; name.remove_prefix(12);}
            else return -1;
        }
        else if (name.starts_with("ffn_norm-")) {offset=0; name.remove_prefix(9);}
        else if(name.starts_with("ffn_swiglu-")){offset=layers; name.remove_prefix(11);}
        else return -1;
        int layer=0;
        auto end=name.data()+name.size();
        auto parsed=std::from_chars(name.data(),end,layer);
        if(parsed.ec!=std::errc{} || parsed.ptr!=end || layer<0 || layer>=layers) return -1;
        return layer+offset;
    }
    void emit(int i, const ggml_tensor *t) {
        const int ncols=i<layers ? width : groups*block;
        check(t->type==GGML_TYPE_F32 && t->ne[0]==ncols && t->ne[1]==batch_size &&
              t->ne[2]==1 && t->ne[3]==1 && ggml_is_contiguous(t), "Invalid tensor "+std::string(t->name)+" "+std::to_string(t->ne[0])+"x"+std::to_string(t->ne[1])+" "+std::to_string(t->type));
        raw.resize(batch_size*ncols);
        ggml_backend_tensor_get(t, raw.data(), 0, raw.size()*sizeof(float));
        if(i>=layers) {
            check(counts[i-layers] == counts[i]+batch_size, "Out-of-order activation pair");
            reduced.resize(groups*batch_size);
            for(int j=0;j<groups*batch_size;++j) {
                double sum=0;
                for(int k=0;k<block;++k) {double v=raw[j*block+k]; sum+=v*v;}
                reduced[j]=float(sum);
            }
        }
        const auto & data=i<layers?raw:reduced;
        bool any=false;
        for(float z : data) { if(!std::isfinite(z)) throw std::runtime_error("Non-finite output"); any |= z!=0; }
        check(any, "All-zero buffer "+std::string(t->name));
        writers[i].write(reinterpret_cast<const char*>(data.data()),data.size()*sizeof(float));
        counts[i]+=batch_size;
    }
    static bool callback(ggml_tensor *t,bool ask,void *user) noexcept {
        auto & state=*static_cast<Capture*>(user);
        int i=index(t->name,state.post);
        if(ask) return i>=0;
        if(i<0) return true;
        try {
            if(state.post && i>=layers) state.record(i-layers,t);
            else state.emit(i,t);
            return true;
        }
        catch(const std::exception &ex){state.error=ex.what();return false;}
    }
};
static void run(const char * model_file, const char * post_corpus) {
    check(Capture::index("pilot_route-51",true)==103 && Capture::index("ffn_norm-0")==0 && Capture::index("ffn_swiglu-51")==103 &&
          Capture::index("ffn_post_norm-3",true)==3 && Capture::index("ffn_norm-3",true)==-1 &&
          Capture::index("ffn_norm-1 (view)")==-1 && Capture::index("ffn_swiglu-52")==-1, "Name self-check");
    Capture cap;
    cap.post=post_corpus!=nullptr;
    auto mp=llama_model_default_params();
    mp.n_gpu_layers=53;
    mp.load_mode=LLAMA_LOAD_MODE_NONE;
    llama_model_ptr m(llama_model_load_from_file(model_file,mp));
    check(m && llama_model_n_embd(m.get())==width && llama_model_n_layer(m.get())==layers, "Wrong model");
    auto cp=llama_context_default_params();
    cp.n_ctx=seq; cp.n_batch=cp.n_ubatch=batch_size;
    cp.n_threads=cp.n_threads_batch=6;
    cp.flash_attn_type=LLAMA_FLASH_ATTN_TYPE_ENABLED;
    cp.cb_eval=Capture::callback;cp.cb_eval_user_data=&cap;
    llama_context_ptr ctx(llama_init_from_model(m.get(),cp));
    check(bool(ctx),"No context");
    llama_batch_ext_ptr batch(llama_batch_ext_init(ctx.get()));
    check(bool(batch),"No batch");
    const auto * vocab=llama_model_get_vocab(m.get());
    std::set<std::vector<llama_token>> seen;
    for(auto phase : {"train","test"}) {
        int docs=std::string_view(phase)=="train"?8:2;
        cap.open(std::string(phase)+".pending");
        for(int d=0;d<docs;++d) {
            std::string path=std::string(post_corpus?post_corpus:"corpus")+"/"+phase+"-"+std::to_string(d)+".txt";
            std::ifstream f(path,std::ios::binary);
            check(bool(f),"Missing "+path);
            std::string text((std::istreambuf_iterator<char>(f)),std::istreambuf_iterator<char>());
            std::vector<llama_token> ids(text.size()+8);
            int total=llama_tokenize(vocab,text.data(),int(text.size()),ids.data(),int(ids.size()),true,false);
            check(total>=seq, "Short source "+path+" count="+std::to_string(total));
            ids.resize(seq);
            check(seen.insert(ids).second, "Repeated segment");
            llama_memory_clear(llama_get_memory(ctx.get()),true);
            for(int start=0;start<seq;start+=batch_size) {
                llama_batch_ext_clear(batch.get());
                for(int j=0;j<batch_size;j++) {
                    llama_pos pos=start+j;
                    int idx=llama_batch_ext_add_token(batch.get(),0,ids[pos]);
                    // Force all rows through the final FFN, not just the final token.
                    check(idx==j && llama_batch_ext_set_pos(batch.get(),idx,&pos) && llama_batch_ext_set_output_logits(batch.get(),idx,true),"Invalid batch");
                }
                int status=llama_process(ctx.get(),LLAMA_PROCESS_TYPE_DECODE,batch.get());
                llama_synchronize(ctx.get());
                check(cap.error.empty(), cap.error);
                check(status==0,"Decode error "+std::to_string(status));
                for(int k=0;k<cap.file_count();++k) check(cap.counts[k]==d*seq+start+batch_size,"Missing/duplicate callback at index "+std::to_string(k)+" rows "+std::to_string(cap.counts[k]));
            }
            std::cout<<path<<" total="<<total<<" used="<<seq<<" layers="<<layers<<std::endl;
        }
        cap.finish(docs*seq);
        if(cap.post) cap.report(phase,docs*seq);
    }
    fs::rename("train.pending","train");
    fs::rename("test.pending","test");
    std::cout<<"OK train=4096 test=1024 FFN=52 "<<(cap.post?"Z=6656":"X=6656 Y=78")<<std::endl;
}
int main(int argc,char **argv) {
    if(argc!=3 && argc!=4) return 2;
    ggml_backend_load_all_from_path(argv[1]);
    llama_backend_init();
    int status=0;
    try {run(argv[2],argc==4?argv[3]:nullptr);}
    catch(const std::exception &ex){std::cerr<<"CAPTURE ERROR "<<ex.what()<<std::endl;status=1;}
    llama_backend_free();
    return status;
}
