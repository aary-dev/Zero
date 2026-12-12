#define ACCELERATE_NEW_LAPACK
#include <cstdio>
#include <cstdlib>
#include <cmath>
#include <string>
#include <vector>
#include <type_traits>
#include <climits>
#include <Accelerate/Accelerate.h>
using I=long long;
template<class T> using V=std::vector<T>;
[[noreturn]] void fail(const char* msg){std::fprintf(stderr,"Zero runtime error: %s\n",msg);std::exit(1);}
void out(I x){std::printf("%lld",x);}
void out(double x){std::printf("%.15g",x);}
void out(bool x){std::fputs(x?"true":"false",stdout);}
void out(const std::string& x){std::fwrite(x.data(),1,x.size(),stdout);}
template<class T> void out(const V<T>& xs){std::putchar('[');for(size_t i=0;i<xs.size();++i){if(i)std::printf(", ");out(static_cast<T>(xs[i]));}std::putchar(']');}
template<class... T> void print(const T&... xs){int n=0;((void(n++?std::putchar(' '):0),out(xs)),...);std::putchar('\n');}
template<class A,class B> auto divide(A a,B b){
 if(b==0)fail("division by zero");
 if constexpr(std::is_integral_v<A> && std::is_integral_v<B>)if(a==LLONG_MIN&&b==-1)fail("division overflow");
 return a/b;
}
template<class A,class B> auto rem(A a,B b){
 if(b==0)fail("modulo by zero");
 if constexpr(std::is_integral_v<A> && std::is_integral_v<B>){if(a==LLONG_MIN&&b==-1)return I(0);return a%b;}
 else return std::fmod(a,b);
}
template<class A,class B> auto power(A a,B b){
 if constexpr(std::is_integral_v<A> && std::is_integral_v<B>){
 if(b<0)fail("negative integer exponent");I r=1;while(b){if(b&1)r*=a;b>>=1;a*=a;}return r;
 }else return std::pow(a,b);
}
template<class T> decltype(auto) at(V<T>& v,I i){if(i<0||size_t(i)>=v.size())fail("array index out of bounds");return v[size_t(i)];}
template<class T> T at(V<T>&& v,I i){return at(v,i);}
template<class A,class B> auto mat(const V<V<A>>& a,const V<V<B>>& b){
 using T=std::common_type_t<A,B>;
 if(a.empty()||b.empty()||b[0].empty())fail("empty matrix");
 size_t m=a.size(),k=b.size(),n=b[0].size();
 for(auto& r:a)if(r.size()!=k)fail("incorrect matrix shape");
 for(auto& r:b)if(r.size()!=n)fail("ragged matrix");
 V<V<T>> c(m,V<T>(n));
 if constexpr(std::is_same_v<T,double>){
 if(m>INT_MAX||n>INT_MAX||k>INT_MAX)fail("matrix too large");
 V<double>x,y,z(m*n);for(auto&r:a)x.insert(x.end(),r.begin(),r.end());for(auto&r:b)y.insert(y.end(),r.begin(),r.end());
 cblas_dgemm(CblasRowMajor,CblasNoTrans,CblasNoTrans,m,n,k,1.,x.data(),k,y.data(),n,0.,z.data(),n);
 for(size_t i=0;i<m;i++)for(size_t j=0;j<n;j++)c[i][j]=z[i*n+j];
 }else for(size_t i=0;i<m;i++)for(size_t p=0;p<k;p++)for(size_t j=0;j<n;j++)c[i][j]+=a[i][p]*b[p][j];
 return c;
}

#include <dispatch/dispatch.h>
template<class T,class F> void fill_range(V<T>& dest,I lo,I hi,F fn){
    if(hi<=lo)return;
    if(lo<0||size_t(hi)>dest.size())fail("parallel range exceeds array");
    auto apply=[&](size_t n){I index=lo+I(n);dest[index]=fn(index);};
    if constexpr(std::is_same_v<T,bool>){
        for(size_t i=0;i<size_t(hi-lo);++i)apply(i);
    }else{
        dispatch_apply_f(size_t(hi-lo),DISPATCH_APPLY_AUTO,&apply,
            [](void* ctx,size_t i){(*static_cast<decltype(apply)*>(ctx))(i);});
    }
}
