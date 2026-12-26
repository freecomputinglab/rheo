#import "/typ/rheo.typ": rheo-metadata-bind

= Posts

#rheo-metadata-bind("posts:p1")
#rheo-metadata-bind("posts:p2")
#rheo-metadata-bind("posts:p3")
#context (rheo-context().metadata-of)("posts:p1").at("title", default: [none])
#context (rheo-context().metadata-of)("posts:p2").at("title", default: [none])
#context (rheo-context().metadata-of)("posts:p3").at("title", default: [none])
