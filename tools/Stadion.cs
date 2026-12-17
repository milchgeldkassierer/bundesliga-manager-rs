using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Collections.Generic;
using System.Windows.Forms;
using System.Reflection;

sealed class Stadium : Form {
    readonly List<Bitmap> tiles = new List<Bitmap>();
    readonly int[,] frames = new int[192,5];
    readonly int[] selection = {2,0,2,2,1};
    readonly string[] labels = {"Kapazität", "Zustand", "Flutlicht", "Tortafel"};
    readonly string[] equipment = {"Keins","Klein","Mittel","Groß"};
    readonly string[][] choices;
    readonly List<Tuple<RectangleF,int,int>> hits = new List<Tuple<RectangleF,int,int>>();
    Bitmap picture;
    readonly Font normal = new Font("Segoe UI", 14, FontStyle.Regular, GraphicsUnit.Pixel);
    readonly Font bold = new Font("Segoe UI", 15, FontStyle.Bold, GraphicsUnit.Pixel);
    readonly Font title = new Font("Segoe UI", 22, FontStyle.Bold, GraphicsUnit.Pixel);
    readonly Color text = Color.FromArgb(230,239,252), muted = Color.FromArgb(161,183,213), gold = Color.FromArgb(255,201,91);
    // Positions refer to top-left corners on the original 138 x 81 grid.
    // Wear changes the artwork only. Capacity and size have independent offsets.
    readonly Point[,,] offsets = new Point[4,2,4];
    readonly Bitmap[,] sprites = new Bitmap[3,6];
    readonly Point[,,] origins = new Point[4,3,3];
    readonly int[] widths = {9,12,15,18,25,32}, heights = {17,22,26,8,11,14};
    Rectangle viewport;
    int drag=-1;
    Point grab, initial;
    string notice="";
    bool Hd {get{return selection[4]==1;}}
    void LoadSprites(){
        using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("fixtures.png"))
        using(var sheet=new Bitmap(stream)){
            for(int r=0;r<3;r++) for(int k=0;k<6;k++){
                int x=k<3?18*k:54+34*(k-3);
                sprites[r,k]=sheet.Clone(new Rectangle(x*6,r*34*6,widths[k]*6,heights[k]*6),System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            }
        }
    }
    Rectangle Position(int size,int kind,int level,bool right) {
        int k=kind*3+level-1,w=widths[k],h=heights[k];
        Point d=offsets[size,kind,level];
        Point origin=origins[size,level-1,kind==1?2:right?1:0];
        return new Rectangle(origin.X+(right?-d.X:d.X),origin.Y+d.Y,w,h);
    }
    Rectangle Current(int obj) {
        int kind=obj/2;
        return Position(selection[0],kind,selection[2+kind],obj==1);
    }
    void Adjust(int kind,int dx,int dy){
        int size=selection[0],level=selection[2+kind];
        if(!Hd || level==0)return;
        var a=Current(kind*2);
        int limit=kind==0?Math.Min(138-Current(1).Right,a.Left):a.Left;
        int max=kind==0?(Current(1).Left-a.Right)/2:138-a.Right;
        dx=Math.Max(-limit,Math.Min(max,dx));
        dy=Math.Max(-a.Top,Math.Min(81-a.Bottom,dy));
        offsets[size,kind,level].Offset(dx,dy);
        RefreshView();
    }
    string Coordinates(int size,int kind,int level) {
        var a=Position(size,kind,level,false);
        return "X "+a.Left+(kind==0?" / "+Position(size,kind,level,true).Left:"")+"    Y "+a.Top;
    }
    string Values() {
        var lines=new List<string>{"HD · 138 × 81 · Ursprung links oben · X nach rechts, Y nach unten",
            "Kapazität\tAusstattung\tGröße\tX links bzw. Tafel\tX rechts\tY\tΔX links bzw. Tafel\tΔY"};
        for(int s=0;s<4;s++)for(int k=0;k<2;k++)for(int l=1;l<4;l++){
            Point d=offsets[s,k,l];
            if(d.IsEmpty && !(s==selection[0] && l==selection[k+2]))continue;
            var a=Position(s,k,l,false);
            lines.Add(String.Join("\t",choices[0][s],labels[k+2],choices[k+2][l],a.X.ToString(),
                k==0?Position(s,k,l,true).X.ToString():"",a.Y.ToString(),d.X.ToString(),d.Y.ToString()));
        }
        return string.Join(Environment.NewLine,lines);
    }
    void Button(Graphics g,RectangleF r,string caption,int action,int arg,bool enabled){
        if(enabled)hits.Add(Tuple.Create(r,action,arg));
        using(var b=new SolidBrush(enabled?Color.FromArgb(43,70,105):Color.FromArgb(23,37,56)))g.FillRectangle(b,r);
        Label(g,caption,normal,enabled?text:Color.FromArgb(106,125,149),r,true);
    }
    void ControlsFor(Graphics g,int x,int y,int k){
        bool active=Hd && selection[k+2]!=0;
        Label(g,k==0?"Flutlichtpaar":"Tortafel",bold,gold,new RectangleF(x,y,140,26),false);
        Label(g,active?Coordinates(selection[0],k,selection[k+2]):Hd?"Nicht eingebaut":"Classic · fest",normal,muted,new RectangleF(x,y+24,215,24),false);
        for(int axis=0;axis<2;axis++){
            int top=y+54+axis*36;
            Label(g,axis==0?"ΔX":"ΔY",bold,muted,new RectangleF(x,top,34,30),false);
            Point d=offsets[selection[0],k,selection[k+2]];
            Button(g,new RectangleF(x+40,top,44,30),"−",5+k,axis*2,active);
            Label(g,active?(axis==0?d.X:d.Y).ToString("+0;-0;0"):"–",bold,text,new RectangleF(x+86,top,65,30),true);
            Button(g,new RectangleF(x+153,top,44,30),"+",5+k,axis*2+1,active);
        }
    }
    int ObjectAt(Point p){
        if(!Hd || !viewport.Contains(p))return -1;
        for(int n=2;n>=0;n--){
            if(selection[2+n/2]==0)continue;
            if(Current(n).Contains((p.X-viewport.Left)*138/viewport.Width,(p.Y-viewport.Top)*81/viewport.Height))return n;
        }
        return -1;
    }
    Stadium() {
        Text = "BMP  ·  Stadion-Debug";
        BackColor = Color.FromArgb(11,22,39);
        DoubleBuffered = true;
        ResizeRedraw = true;
        StartPosition = FormStartPosition.CenterScreen;
        MinimumSize = new Size(760,640);
        var bounds = Screen.PrimaryScreen.WorkingArea;
        ClientSize = new Size(Math.Min(1140,bounds.Width-40),Math.Min(800,bounds.Height-65));
        choices = new [] {
            new [] {"Bis 14.000","14.001 – 34.000","34.001 – 54.000","Ab 54.001"},
            new [] {"Sehr gut / gut","Befriedigend / ausreichend","Mangelhaft / ungenügend"},
            equipment, new [] {"Keine","Klein","Mittel","Groß"},new [] {"Classic","HD"}
        };
        using (var rd = new BinaryReader(Assembly.GetExecutingAssembly().GetManifestResourceStream("stadium.pack"))) {
            for(int i=0;i<192;i++) for(int j=0;j<5;j++) {
                int id = rd.ReadInt32();
                if(id == tiles.Count) {
                    using(var ms=new MemoryStream(rd.ReadBytes(rd.ReadInt32())))
                    using(var b=new Bitmap(ms)) tiles.Add(new Bitmap(b));
                }
                frames[i,j] = id;
            }
            for(int s=0;s<4;s++) for(int l=0;l<3;l++){
                int left=rd.ReadByte(),right=rd.ReadByte(),y=rd.ReadByte();
                origins[s,l,0]=new Point(left,y);
                origins[s,l,1]=new Point(right,y);
                origins[s,l,2]=new Point(rd.ReadByte(),rd.ReadByte());
            }
        }
        LoadSprites();
        RefreshView();
    }
    int Index { get {return ((selection[0]*3+selection[1])*4+selection[2])*4+selection[3];} }
    void RefreshView() {
        notice="";
        if(picture != null) picture.Dispose();
        int i=Index;
        if(selection[4]==0) picture=new Bitmap(tiles[frames[i,0]]);
        else {
            i-=i%16;
            picture=new Bitmap(828,486);
            using(var g=Graphics.FromImage(picture)) {
                int x=0;
                for(int j=1;j<=3;j++) {
                    var b=tiles[frames[i,j]];
                    g.DrawImageUnscaled(b,x,0);
                    x+=b.Width;
                }
                g.DrawImageUnscaled(tiles[frames[i,4]],0,tiles[frames[i,1]].Height);
                if(Hd) for(int n=0;n<3;n++){
                    int k=n/2, level=selection[2+k];
                    if(level==0)continue;
                    var a=Current(n);
                    g.DrawImageUnscaled(sprites[selection[1],3*k+level-1],6*a.X,6*a.Y);
                }
            }
        }
        Invalidate();
    }
    void Label(Graphics g,string value,Font f,Color c,RectangleF r,bool center) {
        using(var brush=new SolidBrush(c))
        using(var sf=new StringFormat {Alignment=center?StringAlignment.Center:StringAlignment.Near, LineAlignment=StringAlignment.Center,FormatFlags=StringFormatFlags.NoWrap})
            g.DrawString(value,f,brush,r,sf);
    }
    void Row(Graphics g,int row,float x,float y,float width) {
        float step=width/choices[row].Length;
        for(int j=0;j<choices[row].Length;j++) {
            var r=new RectangleF(x+step*j,y,step-4,33);
            hits.Add(Tuple.Create(r,row,j));
            bool active=selection[row]==j;
            using(var b=new SolidBrush(active?gold:Color.FromArgb(33,54,82))) g.FillRectangle(b,r);
            Label(g,choices[row][j],normal,active?BackColor:text,r,true);
        }
    }
    protected override void OnPaint(PaintEventArgs e) {
        var g=e.Graphics;
        g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.ClearTypeGridFit;
        int w=ClientSize.Width,h=ClientSize.Height;
        hits.Clear();
        Label(g,"Stadion",title,text,new RectangleF(20,9,110,38),false);
        Label(g,"BILD  "+(9+selection[0]*3+selection[1])+"   ·   "+(selection[0]*3+selection[1]+1)+" von 12",normal,muted,new RectangleF(139,10,250,38),false);
        Label(g,"Tab  ·  Wechseln",normal,muted,new RectangleF(w-316,10,130,38),false);
        Row(g,4,w-196,12,180);
        int height=Math.Min(h-245,(w-262)*81/138),width=height*138/81;
        int left=(w-222-width)/2,top=55+(h-245-height)/2;
        viewport=new Rectangle(left,top,width,height);
        int sx=w-216;
        ControlsFor(g,sx,53,0);
        ControlsFor(g,sx,185,1);
        Button(g,new RectangleF(sx,320,197,30),"Auswahl zurücksetzen",7,0,Hd && (selection[2]+selection[3]>0));
        Button(g,new RectangleF(sx,357,197,30),notice==""?"Werte kopieren":notice,8,0,Hd);
        if(h>=656) Label(g,Hd?"Ziehen oder ± 1 Spielpixel":"Mit Tab zurück zu HD",normal,muted,new RectangleF(sx,390,215,25),false);
        if(Hd && h>=686) Label(g,"+X bewegt Masten nach innen",normal,muted,new RectangleF(sx,417,216,25),false);
        if(Hd && h>=716) Label(g,"+Y bewegt nach unten",normal,muted,new RectangleF(sx,441,216,25),false);
        g.InterpolationMode=selection[4]==0?InterpolationMode.NearestNeighbor:InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode=PixelOffsetMode.Half;
        g.DrawImage(picture,new Rectangle(left,top,width,height),0,0,picture.Width,picture.Height,GraphicsUnit.Pixel);
        using(var p=new Pen(Color.FromArgb(99,125,155)))g.DrawRectangle(p,left-1,top-1,width+1,height+1);
        for(int i=0;i<4;i++){
            int y=h-171+i*40;
            Label(g,labels[i],bold,muted,new RectangleF(20,y,104,33),false);
            Row(g,i,127,y,w-143);
        }
    }
    protected override void OnMouseDown(MouseEventArgs e) {
        if(e.Button!=MouseButtons.Left)return;
        drag=ObjectAt(e.Location);
        if(drag>=0){
            grab=e.Location; initial=offsets[selection[0],drag/2,selection[2+drag/2]];
            Capture=true;return;
        }
        foreach(var hit in hits) if(hit.Item1.Contains(e.Location)){
            int a=hit.Item2,b=hit.Item3;
            if(a<=4){selection[a]=b;RefreshView();}
            else if(a<=6)Adjust(a-5,b==0?-1:b==1?1:0,b==2?-1:b==3?1:0);
            else if(a==7){
                for(int k=0;k<2;k++)offsets[selection[0],k,selection[2+k]]=Point.Empty;
                RefreshView();
            }else{
                try {Clipboard.SetText(Values());notice="Kopiert";}
                catch(System.Runtime.InteropServices.ExternalException){notice="Erneut versuchen";}
                Invalidate();
            }
            return;
        }
    }
    protected override void OnMouseMove(MouseEventArgs e){
        if(drag>=0 && Hd){
            int k=drag/2;
            Point d=offsets[selection[0],k,selection[k+2]];
            int x=(int)Math.Round((e.X-grab.X)*138.0/viewport.Width)*(drag==1?-1:1);
            int y=(int)Math.Round((e.Y-grab.Y)*81.0/viewport.Height);
            Adjust(k,initial.X+x-d.X,initial.Y+y-d.Y);return;
        }
        Cursor=ObjectAt(e.Location)>=0?Cursors.SizeAll:hits.Exists(v=>v.Item1.Contains(e.Location))?Cursors.Hand:Cursors.Default;
    }
    protected override void OnMouseCaptureChanged(EventArgs e){
        if(!Capture)drag=-1;
        base.OnMouseCaptureChanged(e);
    }
    protected override void OnMouseUp(MouseEventArgs e){drag=-1;Capture=false;}
    protected override bool ProcessCmdKey(ref Message msg, Keys key){
        if(key==Keys.Tab){drag=-1;Capture=false;selection[4]^=1;RefreshView();return true;}
        return base.ProcessCmdKey(ref msg,key);
    }
    protected override void Dispose(bool disposing){
        if(disposing){
            if(picture!=null)picture.Dispose();
            foreach(var t in tiles)t.Dispose();
            foreach(var t in sprites)if(t!=null)t.Dispose();
            normal.Dispose();bold.Dispose();title.Dispose();
        }
        base.Dispose(disposing);
    }
    [STAThread] static void Main(){
        Application.EnableVisualStyles();
        #if CHECK
        using(var form=new Stadium()){
            form.ClientSize=new Size(880,760);
            var msg=new Message();
            using(var canvas=new Bitmap(880,760))
            using(var g=Graphics.FromImage(canvas)){
                form.OnPaint(new PaintEventArgs(g,form.ClientRectangle));
                var a=form.Current(1);
                Rectangle area=form.viewport;
                int x=area.Left+(a.Left+3)*area.Width/138;
                int y=area.Top+(a.Top+3)*area.Height/81;
                form.OnMouseDown(new MouseEventArgs(MouseButtons.Left,1,x,y,0));
                var move=new MouseEventArgs(MouseButtons.Left,1,x-22,y+22,0);
                form.OnMouseMove(move);
                form.OnMouseUp(move);
                if(form.Current(1).Left!=a.Left-5 || form.Current(0).Left!=11 || form.Current(0).Top!=a.Top+5)throw new Exception("Drag");
                form.Adjust(1,4,3);
                if(!form.Values().Contains("11\t115\t17\t5\t5"))throw new Exception("Export");
                g.Clear(form.BackColor);
                form.OnPaint(new PaintEventArgs(g,form.ClientRectangle));
                canvas.Save(Path.Combine(Environment.GetEnvironmentVariable("BMP_CHECK_DIR"),"adjusted.png"), System.Drawing.Imaging.ImageFormat.Png);
                form.OnMouseDown(new MouseEventArgs(MouseButtons.Left,1,700,330,0));
                if(form.Current(1)!=a || form.Current(2).X!=57)throw new Exception("Reset");
            }
            for(int i=0;i<192;i++){
                form.selection[0]=i/48;form.selection[1]=i/16%3;
                form.selection[2]=i/4%4;form.selection[3]=i%4;
                for(int j=0;j<2;j++){
                    form.ProcessCmdKey(ref msg,Keys.Tab);
                    if(form.Index!=i || form.selection[4]!=j || form.picture.Width!=(j==0?138:828)) throw new Exception("View");
                    if(j==0){
                        form.Adjust(0,5,5);
                        if(!form.offsets[form.selection[0],0,form.selection[2]].IsEmpty)throw new Exception("Classic");
                    } else {
                        for(int k=0;k<2;k++)if(form.selection[k+2]>0){
                            var start=form.Current(k*2);
                            int right=k==0?form.Current(1).Left:0;
                            form.Adjust(k,3,7);
                            if(form.Current(k*2).X!=start.X+3 || form.Current(k*2).Y!=start.Y+7)throw new Exception("Offset");
                            if(k==0 && (form.Current(1).Left!=right-3 || form.Current(1).Top!=start.Top+7))throw new Exception("Mirror");
                            form.ProcessCmdKey(ref msg,Keys.Tab);
                            form.ProcessCmdKey(ref msg,Keys.Tab);
                            if(form.Current(k*2).X!=start.X+3)throw new Exception("Tab");
                            form.Adjust(k,500,500);
                            if(form.Current(k*2).Bottom!=81 || form.Current(k*2).Right>138)throw new Exception("Bounds");
                            form.Adjust(k,-500,-500);
                            if(form.Current(k*2).Top!=0 || form.Current(k*2).Left<0)throw new Exception("Bounds");
                            form.offsets[form.selection[0],k,form.selection[k+2]]=Point.Empty;
                            form.RefreshView();
                        }
                    }
                    if(i%16==15 || i==96 || i==106)using(var b=new Bitmap(880,760)){
                        using(var g=Graphics.FromImage(b)){g.Clear(form.BackColor);form.OnPaint(new PaintEventArgs(g,form.ClientRectangle));}
                        b.Save(Path.Combine(Environment.GetEnvironmentVariable("BMP_CHECK_DIR"),"test"+i+"-"+j+".png"), System.Drawing.Imaging.ImageFormat.Png);
                    }
                }
            }
        }
#else
        Application.Run(new Stadium());
#endif
    }
}
