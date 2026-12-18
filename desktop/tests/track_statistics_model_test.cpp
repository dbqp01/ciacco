#include "track_statistics_model.h"
#include <QCoreApplication>
#include <QElapsedTimer>
#include <cstdio>
int main(int argc,char**argv){
 QCoreApplication app(argc,argv);
 for(const int n:{504,5040}){
  TrackStatisticsModel model; QVariantList rows;
  for(int i=1;i<=n;++i){rows.push_back(QVariantMap{{"id",i},{"path",QString::number(i)},{"love",1},{"rating",8}});}
  int r=0,d=0,pending=-1;
  QObject::connect(&model,&TrackStatisticsModel::modelReset,[&](){++r;});
  QObject::connect(&model,&TrackStatisticsModel::dataChanged,[&](auto first,auto last,auto roles){
    if(first!=last||first.row()!=pending||roles!=QList<int>{TrackStatisticsModel::PlayCount})qFatal("wrong notification");
    ++d;
  });
  model.replace(rows);
  QElapsedTimer t;t.start();
  for(int i=1;i<=500;++i){
    pending=(i*37)%n; const int id=pending+1;
    const QVariantMap p{{"id",id},{"path",QString::number(id)},{"playCount",i}};
    auto wrong=p;wrong.insert("path","other");
    if(model.applyDelta(wrong)||!model.applyDelta(p)||model.applyDelta(p))return 2;
    const auto idx=model.index(pending,0);
    if(model.data(idx,TrackStatisticsModel::Love).toInt()!=1 || model.data(idx,TrackStatisticsModel::Rating).toInt()!=8 ||
       model.data(idx,TrackStatisticsModel::PlayCount).toInt()!=i)return 3;
  }
  if(r!=1||d!=500)return 4;
  printf("%d rows: 500 precise per-row notifications, stale/duplicate rejected, no resets after 500, %lld us total\n",n,t.nsecsElapsed()/1000);
 }
}
