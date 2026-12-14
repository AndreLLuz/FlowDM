use super::*;
#[link(name="comctl32")]
extern "system" {
    fn ImageList_Create(w:i32,h:i32,flags:u32,initial:i32,grow:i32)->Handle;
    fn ImageList_AddMasked(list:Handle,bmp:Handle,key:u32)->i32;
    fn ImageList_Destroy(list:Handle)->i32;
}
#[link(name="gdi32")]
extern "system" {
    fn CreateBitmap(w:i32,h:i32,planes:u32,bits:u32,data:*const c_void)->Handle;
}
static mut LIST: Handle = null_mut();
pub unsafe fn install(tree:Hwnd, size:i32) {
    let size=size.max(16);
    let list=ImageList_Create(size,size,0x21,10,1);
    if list.is_null(){return;}
    for i in 0..10 {
        let mut pixels=vec![0x00ff00ffu32;(size*size) as usize];
        let mut rect=|x:i32,y:i32,w:i32,h:i32,c:u32| {
            for yy in y*size/16..(y+h)*size/16 {
                for xx in x*size/16..(x+w)*size/16 {
                    if xx>=0 && yy>=0 && xx<size && yy<size {pixels[(yy*size+xx) as usize]=c;}
                }
            }
        };
        if matches!(i,0|7|8|9) {
            rect(1,3,7,3,0xc18a29); rect(1,5,14,9,0xc18a29);
            rect(2,6,12,7,0xffd66b); rect(2,6,12,1,0xffedaa);
            if i==7 {rect(9,7,3,5,0x32b75b);rect(7,10,7,2,0x32b75b);rect(8,12,5,1,0x32b75b);rect(9,13,3,1,0x32b75b);}
            if i==8 {rect(7,10,2,2,0x3689df);rect(9,11,2,2,0x3689df);rect(11,9,2,3,0x3689df);rect(13,7,2,3,0x3689df);}
            if i==9 {rect(3,1,7,2,0xffd66b);}
        } else if i==1 || i==2 {
            rect(3,1,10,14,0x9ba7b3);rect(4,2,8,12,0xf4f6fa);
            if i==1 {for y in 3..12 {rect(7+y%2,y,2,1,0xb48039);}rect(7,12,3,2,0xb48039);}
            else {rect(5,6,6,1,0x839ab3);rect(5,9,6,1,0x839ab3);rect(5,11,4,1,0x839ab3);}
        } else if i==3 {
            rect(6,3,2,9,0x329edb);rect(12,2,2,8,0x329edb);rect(7,2,7,3,0x329edb);rect(3,11,5,3,0x329edb);rect(9,9,5,3,0x329edb);
        } else if i==4 || i==5 {
            rect(1,3,14,11,0x667e99);rect(2,4,12,9,0xcee4f7);
            if i==4 {rect(2,4,12,3,0x7275c5);rect(3,5,1,1,0xffffff);}
            else {rect(1,3,3,11,0x335b80);rect(12,3,3,11,0x335b80);for y in [4,7,10]{rect(2,y,1,2,0xffffff);rect(13,y,1,2,0xffffff);}}
        } else {
            rect(2,3,3,8,0x9973df);rect(11,3,3,8,0x9973df);rect(3,10,3,3,0x9973df);rect(10,10,3,3,0x9973df);rect(5,12,6,2,0x9973df);rect(2,3,3,2,0xd6c4ff);rect(11,3,3,2,0xd6c4ff);
        }
        let bmp=CreateBitmap(size,size,1,32,pixels.as_ptr().cast());
        if bmp.is_null(){ImageList_Destroy(list);return;}
        let result=ImageList_AddMasked(list,bmp,0xff00ff);
        DeleteObject(bmp);
        if result<0 {ImageList_Destroy(list);return;}
    }
    SendMessageW(tree,0x1109,0,list as isize);
    LIST=list;
}
pub unsafe fn release(){if !LIST.is_null(){ImageList_Destroy(LIST);LIST=null_mut();}}
